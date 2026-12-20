#include "features.h"
#include <chrono>
#include <utility>
#include <memory>
#include <xrt/xrt_device.h>
#include <xrt/xrt_bo.h>
#include <xrt/xrt_hw_context.h>
#include <xrt/experimental/xrt_elf.h>
#include <xrt/experimental/xrt_ext.h>
#include <fcntl.h>
#include <io.h>

namespace gigaam {
class NativeGraph {
public:
    NativeGraph(const fs::path& directory, int capacity)
        : layout_(capacity),
          device_(0),
          elf_(read_elf(directory / "design.elf")),
          context_(device_, elf_),
          kernel_(xrt::ext::kernel(context_, "main:sequence")),
          input_(device_, layout_.input_words() * sizeof(std::uint16_t), xrt::bo::flags::host_only, 0),
          output_(device_, layout_.output_words() * sizeof(std::uint16_t), xrt::bo::flags::host_only, 0),
          scratch_(device_, checked_scratch_size(directory / "scratch.bin", capacity), xrt::bo::flags::host_only, 0),
          run_(kernel_) {
        std::ifstream weights(directory / "scratch.bin", std::ios::binary);
        weights.read(scratch_.map<char*>(), static_cast<std::streamsize>(scratch_.size()));
        if (!weights) throw std::runtime_error("Cannot load GigaAM NPU weights");
        scratch_.sync(XCL_BO_SYNC_BO_TO_DEVICE);
        run_.set_arg(0, input_);
        run_.set_arg(1, output_);
        run_.set_arg(2, scratch_);
    }

    int capacity() const { return layout_.frames; }

    std::string recognize(const Features& features, const std::vector<std::string>& vocabulary) {
        auto prepared = pack(features, layout_);
        std::copy(prepared.begin(), prepared.end(), input_.map<std::uint16_t*>());
        input_.sync(XCL_BO_SYNC_BO_TO_DEVICE);
        run_.start();
        auto state = run_.wait(std::chrono::milliseconds(5000));
        if (state != ERT_CMD_STATE_COMPLETED) {
            if (state == ERT_CMD_STATE_TIMEOUT) run_.abort();
            throw std::runtime_error("GigaAM NPU inference failed or exceeded its time limit");
        }
        output_.sync(XCL_BO_SYNC_BO_FROM_DEVICE);
        return decode(output_.map<const std::uint16_t*>(), (features.valid + 3) / 4, vocabulary);
    }

private:
    static xrt::elf read_elf(const fs::path& path) {
        std::ifstream stream(path, std::ios::binary);
        if (!stream) throw std::runtime_error("Cannot open GigaAM NPU program");
        return xrt::elf(stream);
    }

    static std::size_t checked_scratch_size(const fs::path& path, int capacity) {
        const auto size = fs::file_size(path);
        std::uintmax_t expected = 0;
        switch (capacity) {
        case 500: expected = 600873600; break;
        case 1000: expected = 628697728; break;
        case 2000: expected = 684583552; break;
        case 3000: expected = 740231808; break;
        default: throw std::runtime_error("Unsupported GigaAM NPU shape");
        }
        if (size != expected) throw std::runtime_error("Unexpected GigaAM NPU weights size");
        return static_cast<std::size_t>(size);
    }

    Layout layout_;
    xrt::device device_;
    xrt::elf elf_;
    xrt::hw_context context_;
    xrt::kernel kernel_;
    xrt::bo input_, output_, scratch_;
    xrt::run run_;
};

class Service {
public:
    explicit Service(fs::path model)
        : root_(std::move(model)), preprocessor_(root_ / "preprocessor.onnx"),
          vocabulary_(tokens(root_ / "tokens.txt")) {
        select(500);
    }

    std::string recognize(std::vector<float>& audio) {
        auto data = preprocessor_.run(audio.data(), audio.size());
        const int bucket = data.frames <= 500 ? 500 : data.frames <= 1000 ? 1000
                           : data.frames <= 2000 ? 2000 : 3000;
        select(bucket);
        return graph_->recognize(data, vocabulary_);
    }

private:
    void select(int bucket) {
        if (graph_ && graph_->capacity() == bucket) return;
        graph_.reset();
        graph_ = std::make_unique<NativeGraph>(root_ / "native-bundles" / std::to_string(bucket), bucket);
    }

    fs::path root_;
    Preprocessor preprocessor_;
    std::vector<std::string> vocabulary_;
    std::unique_ptr<NativeGraph> graph_;
};

void reply(std::uint32_t status, const std::string& text) {
    const std::uint32_t bytes = static_cast<std::uint32_t>(text.size());
    std::cout.write(reinterpret_cast<const char*>(&status), sizeof(status));
    std::cout.write(reinterpret_cast<const char*>(&bytes), sizeof(bytes));
    std::cout.write(text.data(), bytes);
    std::cout.flush();
    if (!std::cout) throw std::runtime_error("GigaAM NPU reply pipe closed");
}
} // namespace gigaam

int wmain(int argc, wchar_t** argv) {
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
    try {
        if (argc != 2) throw std::runtime_error("Expected GigaAM NPU package directory");
        gigaam::Service service(argv[1]);
        gigaam::reply(0, "");
        for (;;) {
            std::uint32_t count = 0;
            if (!std::cin.read(reinterpret_cast<char*>(&count), sizeof(count))) break;
            if (count == 0 || count > 480000) throw std::runtime_error("Invalid GigaAM audio sample count");
            std::vector<float> audio(count);
            if (!std::cin.read(reinterpret_cast<char*>(audio.data()), audio.size() * sizeof(float))) {
                throw std::runtime_error("Truncated GigaAM audio");
            }
            gigaam::reply(0, count < 400 ? std::string{} : service.recognize(audio));
        }
    } catch (const std::exception& e) {
        try { gigaam::reply(1, e.what()); } catch (...) {}
        return 1;
    }
}
