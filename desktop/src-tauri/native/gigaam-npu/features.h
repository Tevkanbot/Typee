#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <bit>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <limits>
#include <stdexcept>
#include <string>
#include <vector>
#include <onnxruntime_cxx_api.h>

namespace gigaam {
namespace fs = std::filesystem;
constexpr int kFeatureBins = 64;
constexpr int kVocabulary = 146;
constexpr int kOutputStride = 256;
constexpr int kBlank = 145;
constexpr std::uint16_t kOne = 0x3f80;
constexpr std::uint16_t kMaskedKey = 0xc480;  // -1024 in BF16.

std::uint16_t bf16(float value) {
    auto bits = std::bit_cast<std::uint32_t>(value);
    if ((bits & 0x7f800000u) == 0x7f800000u &&
        (bits & 0x007fffffu) != 0) {
        return static_cast<std::uint16_t>((bits >> 16) | 0x0040);
    }
    bits += 0x7fffu + ((bits >> 16) & 1);
    return static_cast<std::uint16_t>(bits >> 16);
}

float from_bf16(std::uint16_t value) {
    return std::bit_cast<float>(std::uint32_t(value) << 16);
}

struct Features {
    std::vector<float> data;
    int frames;
    int valid;
};

class Preprocessor {
public:
    explicit Preprocessor(const fs::path& path)
        : env_(ORT_LOGGING_LEVEL_ERROR, "Typee GigaAM NPU"),
          options_{}, session_(nullptr) {
        options_.SetIntraOpNumThreads(1);
        options_.SetInterOpNumThreads(1);
        session_ = Ort::Session(env_, path.c_str(), options_);
    }

    Features run(float* samples, std::size_t count) {
        if (count < 400 || count > 480000) {
            throw std::invalid_argument("Unsupported audio length for GigaAM");
        }
        if (!std::all_of(samples, samples + count, [](float sample) {
                return std::isfinite(sample);
            })) {
            throw std::invalid_argument("Non-finite audio samples");
        }
        auto memory = Ort::MemoryInfo::CreateCpu(OrtArenaAllocator, OrtMemTypeDefault);
        const std::int64_t sample_count = static_cast<std::int64_t>(count);
        std::int64_t dims[] = {1, sample_count};
        std::int64_t lens[] = {1};
        auto n = sample_count;
        std::array<Ort::Value, 2> inputs{
            Ort::Value::CreateTensor<float>(memory, samples, count, dims, 2),
            Ort::Value::CreateTensor<std::int64_t>(memory, &n, 1, lens, 1)};
        const char* input_names[] = {"waveforms", "waveform_lengths"};
        const char* output_names[] = {"features", "feature_lengths"};
        auto results = session_.Run(Ort::RunOptions{}, input_names, inputs.data(), 2,
                                    output_names, 2);
        auto shape = results[0].GetTensorTypeAndShapeInfo().GetShape();
        auto valid = results[1].GetTensorData<std::int64_t>()[0];
        if (shape.size() != 3 || shape[0] != 1 || shape[1] != kFeatureBins ||
            shape[2] <= 0 || shape[2] > 3000 || valid <= 0 || valid > shape[2]) {
            throw std::runtime_error("Invalid GigaAM preprocessor output shape");
        }
        auto ptr = results[0].GetTensorData<float>();
        return {std::vector<float>(ptr, ptr + shape[2] * kFeatureBins),
                static_cast<int>(shape[2]), static_cast<int>(valid)};
    }

private:
    Ort::Env env_;
    Ort::SessionOptions options_;
    Ort::Session session_;
};

struct Layout {
    int frames;
    int encoded;

    explicit Layout(int capacity)
        : frames(capacity), encoded(((capacity / 4 + 127) / 128) * 128) {
        if (frames != 500 && frames != 1000 && frames != 2000 && frames != 3000) {
            throw std::invalid_argument("Unknown GigaAM ELF layout");
        }
    }

    std::size_t input_words() const {
        return std::size_t(frames) * 64 * 32 * 2 +
            std::size_t(frames / 2) * 31 * 32 +
            std::size_t(frames / 4) * 15 * 64 +
            std::size_t(encoded) * 12 * 64 + std::size_t(encoded / 2) * 16 * 64 +
            std::size_t(encoded) * 768 + std::size_t(encoded) * encoded;
    }

    std::size_t output_words() const {
        return std::size_t(encoded) * kOutputStride;
    }
};

// The compiler package lists these eight BF16 tensors in input argument order.
// All sizes are multiples of the IRON 64-byte alignment.
std::vector<std::uint16_t> pack(const Features& data, const Layout& layout) {
    if (data.frames > layout.frames || data.valid <= 0 || data.valid > data.frames ||
        data.data.size() != std::size_t(data.frames) * kFeatureBins) {
        throw std::invalid_argument("Audio exceeds GigaAM ELF capacity");
    }
    const auto F = layout.frames;
    const auto T = layout.encoded;
    const int valid = (data.valid + 3) / 4;
    std::vector<std::uint16_t> result(layout.input_words(), 0);
    auto* out = result.data();
    // Causal 3x3 convolution. CPU only copies input into columns and pads.
    for (int t = 0; t < F; ++t) {
        for (int f = 0; f < kFeatureBins; ++f) {
            auto* row = out + (std::size_t(t) * 64 + f) * 32;
            for (int r = 0; r < 3; ++r) {
                for (int c = 0; c < 3; ++c) {
                    const int time = t + r - 2;
                    const int bin = f + c - 1;
                    if (time >= 0 && time < data.valid && bin >= 0 && bin < 64) {
                        row[r * 3 + c] = bf16(data.data[std::size_t(bin) * data.frames + time]);
                    }
                }
            }
        }
    }
    out += std::size_t(F) * 64 * 32;
    std::fill_n(out, std::size_t(data.valid) * 64 * 32, kOne);
    out += std::size_t(F) * 64 * 32;
    std::fill_n(out, std::size_t((data.valid + 1) / 2) * 31 * 32, kOne);
    out += std::size_t(F / 2) * 31 * 32;
    std::fill_n(out, std::size_t(valid) * 15 * 64, kOne);
    out += std::size_t(F / 4) * 15 * 64;
    for (int t = valid; t < T; ++t) {
        for (int head = 0; head < 12; ++head) {
            out[(std::size_t(t) * 12 + head) * 64 + 32] = kMaskedKey;
        }
    }
    out += std::size_t(T) * 12 * 64;
    for (int t = (valid + 1) / 2; t < T / 2; ++t) {
        for (int head = 0; head < 16; ++head) {
            out[(std::size_t(t) * 16 + head) * 64 + 32] = kMaskedKey;
        }
    }
    out += std::size_t(T / 2) * 16 * 64;
    std::fill_n(out, std::size_t(valid) * 768, kOne);
    out += std::size_t(T) * 768;
    const auto divisor = bf16(1.0f / static_cast<float>(valid));
    for (int t = 0; t < T; ++t) {
        std::fill_n(out + std::size_t(t) * T, valid, divisor);
    }
    return result;
}

std::vector<std::string> tokens(const fs::path& path) {
    std::ifstream input(path);
    if (!input) throw std::runtime_error("Cannot open CTC tokens");
    std::vector<std::string> result(kVocabulary);
    std::string line;
    while (std::getline(input, line)) {
        const auto sep = line.find_last_of(' ');
        if (sep == std::string::npos) throw std::runtime_error("Malformed CTC token");
        auto index = std::stoi(line.substr(sep + 1));
        if (index < 0 || index >= kVocabulary) throw std::runtime_error("Invalid CTC token index");
        result[index] = line.substr(0, sep);
    }
    if (std::any_of(result.begin(), result.end(), [](const auto& token){return token.empty();})) {
        throw std::runtime_error("Incomplete CTC vocabulary");
    }
    return result;
}

std::string decode(const std::uint16_t* logits, int valid,
                   const std::vector<std::string>& vocabulary) {
    std::string result;
    int prior = kBlank;
    for (int t = 0; t < valid; ++t) {
        const auto* row = logits + std::size_t(t) * kOutputStride;
        int best = 0;
        for (int i = 1; i < kVocabulary; ++i) {
            if (from_bf16(row[i]) > from_bf16(row[best])) best = i;
        }
        if (best != kBlank && best != prior) result += vocabulary.at(best);
        prior = best;
    }
    const std::string word_start = "\xe2\x96\x81";
    std::size_t pos = 0;
    while ((pos = result.find(word_start, pos)) != std::string::npos) {
        result.replace(pos, word_start.size(), " ");
        ++pos;
    }
    const auto first = result.find_first_not_of(' ');
    if (first == std::string::npos) return {};
    return result.substr(first, result.find_last_not_of(' ') - first + 1);
}
} // namespace gigaam
