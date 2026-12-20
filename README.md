<div align="center">

# Typee

**Local voice typing for Windows.**

Typee is a source-available voice typing app for Windows 11. Its goal is natural, accurate dictation directly into any app, with speech processing on the device and low resource usage.

[![Windows](https://img.shields.io/badge/Windows-x64-0b7285?style=flat-square)](docs/platforms.md)
[![ITex contributions](https://img.shields.io/badge/ITex-1.0.0-0b7285?style=flat-square)](LICENSE.MD)
[![Sotto base](https://img.shields.io/badge/Sotto%20base-MIT-0b7285?style=flat-square)](docs/licenses/SOTTO-MIT.txt)

**[Development builds](https://github.com/Tevkanbot/Typee/actions)** · [Features](#features) · [Get started](#get-started) · [Documentation](docs/README.md)

English · [Русский](README.ru.md)

</div>

## Development status

Typee is in early development. Its initial implementation uses the MIT-licensed [Sotto v0.5.0](https://github.com/stofll/Sotto/tree/v0.5.0) by Stofl, including its Rust speech pipeline, dictionaries and Windows integration.

Development priorities include better recognition of mixed-language and technical speech, personalized vocabulary, streaming recognition, hardware acceleration, optional local text correction and a native Rust interface. These are development goals. The current development build carries the existing Sotto interface and executable names.

## Download

Before downloading, review the [licensing scope](LICENSE_SCOPE.md) and the [ITex terms for designated contributions](LICENSE.MD). Download the Typee 0.1.0 Windows x64 portable development artifact from the latest successful [Windows portable workflow](https://github.com/Tevkanbot/Typee/actions/workflows/portable.yml), or run `build.cmd` from `main`. See the [portable build instructions](docs/portable.md#building-from-typee). This is an unsigned development build based on Sotto v0.5.0.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-en-dark.png" />
  <img src="docs/images/settings-en-light.png" width="1200" alt="Sotto settings: dictation shortcut, recording mode, language, microphone, and automatic pasting" />
</picture>

*The interface previews throughout this README show the current Sotto-based implementation with demonstration data.*

## Features

### Dictate where you work

Start and stop recording with a hotkey, or hold it for push-to-talk. Send the result straight to the active text field or copy it to the clipboard. Use voice for a quick reply, a longer note, or a detailed prompt.

### Transcribe offline

Download a model once and recognize speech on your computer, even without an internet connection. Local dictation is free, with no per-minute limits.

The catalog includes Whisper, GigaAM, Omnilingual, Nemotron, Canary, Moonshine, SenseVoice, Zipformer, and Parakeet. Search by name, filter by language or downloaded models, and compare languages, download size, estimated memory, and speed indicators before choosing.

See the [model guide](docs/models.md) for languages and download sizes.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/models-en-dark.png" />
  <img src="docs/images/models-en-light.png" width="1200" alt="Sotto model catalog with search, language filters, GigaAM, Omnilingual, Nemotron, and Canary; Whisper is collapsed and more models are available by scrolling" />
</picture>

### See words as you speak

Streaming models show a live draft in the overlay when its layout includes text. Follow recognition without opening the main window, see recording and processing status, and cancel a session from the overlay.

### Build your own overlay

Open **Settings → Overlay** to pick a ready-made template or **Open the constructor** to assemble your own. Start with a pill, bead, card, stack, island, captions, or mini shell; add a voice level, timer, recording indicator, language/model label, and streaming draft wherever the shell has room.

- **Compose visually:** click or drag parts into the preview, move them between regions, and choose drawings such as bars, pixels, an oscilloscope, a dot matrix, or an orb.
- **Style it:** adjust color, size, corners, stroke, fill, voice glow, font, and motion. Set screen position and edge offset in Overlay settings.
- **Preview each state:** try recording, streaming, processing, insertion, errors, and the recording-limit countdown with a simulated voice. Customize the processing animation and insertion confirmation too.
- **Keep your favorites:** changes apply automatically; save up to eight named templates to switch between later. Each keeps its composition, color, and size without changing screen position.

![Overlay constructor: create a graphite matrix bead, then a light overlay with streaming text, and save both as templates](docs/images/overlay-constructor-en.gif)

*Recorded in Sotto's actual constructor with synthetic app state and its built-in simulated voice; no microphone or speech recognition is running.*

The constructor preview and recording window render the same overlay components. Your composition is saved locally, and changes also apply to an open overlay. The cancel control remains available in every design. See [Overlay appearance](docs/overlay.md) for the full guide.

### Clean up text locally

Remove filler sounds, verbal tics, repeated words, recognition artifacts, and extra spaces; choose whether sentences get capitals and a final full stop, or read like a chat message. Enable conservative Russian spelling correction or paragraph grouping when useful. Every cleanup step except comma and space cleanup can be switched off, and the live before/after preview lets you try the result without dictating.

Enable built-in term dictionaries or create your own sets for names, brands, and specialist vocabulary. Add explicit replacement rules for words, phrases, substrings, or regular expressions, with case controls and JSON import/export. See [Dictionaries and cleanup](docs/dictionaries.md) for matching behavior and limits.

### Add AI processing when you need it

Connect an optional LLM for punctuation and formatting, and save your instructions as reusable profiles. The LLM tidies what you said rather than rewriting it: an answer that drops a negation, a number or a name, or loses a large part of the text, is replaced by the local result. Long texts are processed in parts, and each profile chooses how much a reasoning model may think. Use OpenAI, Anthropic, Gemini, or an OpenAI-compatible service, including local Ollama and LM Studio. Apply a profile to dictation, process pasted text manually, or reprocess a history entry and review the changes before accepting them.

Cloud speech recognition is also available through configured provider profiles: any OpenAI-compatible transcription endpoint such as OpenAI or Groq, ElevenLabs Scribe, MAI-Transcribe on Azure Speech, or Gemini Transcribe. ElevenLabs and Azure Speech profiles only transcribe and cannot process text. Gemini sends audio inline, which limits one recording to about seven minutes. Local recognition and cleanup work without these integrations; external providers may charge for usage.

### Transcribe recordings

Open **LLM processing → Process the text**, then choose or drop an audio file. Any downloaded local model can transcribe files. A configured cloud speech provider can also transcribe files when cloud recognition is selected.

File transcription stays in that panel, separate from dictation history and automatic pasting. It does not require an LLM connection.

### Revisit what you said

Search and filter dictation history stored on your computer, copy an earlier result, inspect its original text, or delete individual entries or a selection. Configure retention by age and entry count.

Enable **Settings → Advanced → Save audio recordings** to listen to future dictations from history. Audio saving is off by default and has its own retention limit; the play button appears only for entries with a saved recording.

Statistics show usage over selected periods and estimate typing time saved using your configured typing speed.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-en-dark.png" />
  <img src="docs/images/history-en-light.png" width="1200" alt="Sotto dictation history with example notes, search, filters, saved-recording playback, copying, and LLM processing" />
</picture>

### Fit dictation into your day

Choose and test your microphone, configure the hotkey and recording mode, and use optional audio ducking during recording. Sound cues mark the start and end of a recording, the inserted text and errors: pick a set of sounds, take any cue from another set or from your own audio file, and set each cue's volume or silence it. A configurable recording limit stops and transcribes a forgotten session; idle model unloading frees memory between sessions. The interface supports Russian and English, light and dark themes, and a custom accent color independent of the overlay.

## Get started

### 1. Download and run

Unpack the [portable ZIP](docs/portable.md) into a writable folder and launch `Sotto.exe`. Windows may warn on first launch because the development build is unsigned. Portable copies are updated manually. See [troubleshooting](docs/troubleshooting.md) for startup problems.

### 2. Choose a model

The first-launch introduction helps you download a local model, configure the hotkey, and choose a microphone. You can skip it and reopen it later from **Help → Repeat introduction**.

To change models later, open **Models**, download a model for your language, and select it for dictation. For example, GigaAM v3 recognizes Russian, while Whisper and Parakeet TDT v3 offer multilingual options; Nemotron 3.5 supports a multilingual streaming draft.

### 3. Dictate your first phrase

Place the cursor in a text field and use your configured hotkey:

- **Toggle mode:** press to start, speak, then press again to finish.
- **Push-to-talk:** hold while speaking and release to finish.

## Privacy

Local recognition is the default. Audio is sent to a cloud speech provider only when you configure and use one; cloud LLM processing sends text to your chosen provider.

The current implementation includes configurable telemetry and optional cloud providers. Typee’s development goal is a fully local mode. See [Privacy](docs/privacy.md) and [Telemetry](docs/telemetry.md) for the current behavior.

## Documentation and contributing

- [Documentation](docs/README.md) — models, platforms, privacy, and troubleshooting.
- [Local command line](docs/cli.md) — Windows and macOS builds include `sotto` for searching dictation history, previewing corrections and preparing dictionary imports. Run `.\bin\sotto.exe --help` from the extracted portable folder.
- [Development](docs/development.md) — prerequisites and building from source.
- [Contributing](CONTRIBUTING.md) and [Testing](docs/testing.md) — contributing changes and required checks.
- [Support](SUPPORT.md) — questions and bug reports; [Security](SECURITY.md) — private vulnerability reporting.

## License

Typee adopts [ITex License 1.0.0](LICENSE.MD) for expressly designated original contributions, as specified in the [licensing scope](LICENSE_SCOPE.md). The current application is based on [Sotto](https://github.com/stofll/Sotto), copyright © 2026 Stofl, and retains its original [MIT license](docs/licenses/SOTTO-MIT.txt). Existing rights under MIT and other independent licenses remain available, including their commercial permissions.

For materials covered by ITex, personal use, businesses and organizational groups with at most ten people, educational organizations, and nonprofits qualify for free use within the stated conditions. Educational and nonprofit exemptions have no headcount or funding limit for qualifying activities. ITex permits study, modification and free redistribution under its terms. Other organizational use and the paid commercialization specified in Section 5 require separate permission. The [full text](LICENSE.MD) is authoritative.

Portable builds include the original notices, ITex text and scope, dependency inventory, corresponding MPL source materials and download-model provenance. Speech model weights are obtained separately and have their own terms. See the [legal review](docs/LICENSING_REVIEW.en.md) and [model licensing evidence](docs/licenses/model-license-sources.json). Provider names and logos belong to their respective owners and do not imply affiliation or endorsement.
