# Portable version for Windows

Download `Sotto-<version>-windows-x64-portable.zip` from a release, unpack it into a writable folder, and run `Sotto.exe`. No installer is required. The machine must have the Microsoft Edge WebView2 Runtime.

A `portable.flag` file next to the EXE enables portable mode. Settings, window size, models, history, and logs are stored in a sibling `data` folder.

Run `.\bin\sotto.exe --help` from the extracted folder to use the included [command line](cli.md#choose-a-profile). It uses the portable profile. The ZIP leaves `PATH` unchanged, so a bare `sotto` command could select an installed copy.

API keys stay in the Windows Credential Manager: on another machine they must be entered again. Autostart is not registered in portable mode.

To update, right-click the tray icon, choose **Quit** in the system menu, and replace the app files from the new ZIP, keeping `data` and `portable.flag`. The update installer is disabled in portable mode. The installed copy and the portable copy must not run at the same time.

## Building

After a Windows release bundle build, run the following from the repository root. The bundle hook prepares `bin\sotto.exe` alongside the desktop build.

```powershell
./scripts/build-portable.ps1 -BinaryDirectory ./desktop/src-tauri/target/release -OutputPath ./artifacts/Sotto-portable.zip
```

If `--target` is used, add the target triplet to the build directory path. The script packs both executables, the reviewed DLLs, the license and source notices, and the mode marker. It uses the project Cargo and pnpm dependencies to generate the notice inventory and includes a verified Eigen source archive. A local copy of that exact archive can be supplied through `TYPEE_EIGEN_SOURCE_ARCHIVE`. The script validates all indexed notices and checks the extracted ZIP before returning it. The release workflow attaches the ZIP to the release draft.

## Building from Typee

With Git and an authenticated GitHub CLI installed, run `build.cmd` from `main` or a `portable/*` branch in the public `Tevkanbot/Typee` repository. Commit source changes first. The command pushes the current commit, waits for its Windows Actions job, downloads the matching artifact, checks the ZIP's SHA-256 and extracts it into a new directory under `tools/portable/`. It checks the licensing inventory, indexed file digests and source commit, and prints the paths to the ZIP and executable. Untracked files are excluded, and each download has a separate portable profile.

The workflow builds the CPU variant with the pinned Node, Rust, Sherpa and Cargo dependencies. It caches the pnpm store, Cargo dependencies and verified Sherpa archive. Artifacts expire after one day. An expired artifact or a failed completed run triggers a rebuild. Use `build.cmd -Rebuild` to explicitly rerun a completed build.

The output is an unsigned development package. A standard Windows GitHub-hosted runner in a public repository is free under [GitHub Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions). The command checks repository visibility before pushing. The default cache allowance is 10 GB per repository. Keep the default limit and standard runner to avoid paid capacity.

## Licensing / Лицензирование

Read the [licensing scope](../LICENSE_SCOPE.md) and [ITex License 1.0.0](../LICENSE.MD) before downloading materials offered under ITex. The application from Sotto retains MIT rights. The ZIP includes the original MIT, ITex and its SHA-256, the scope, original third-party notices, `licenses/NOTICE-INDEX.json`, `licenses/native-components.json`, `licenses/model-license-inventory.json`, and the corresponding MPL source material in `licenses/sources`. See `licenses/SOURCE-ACCESS.md` in the archive for the exact source commit and instructions. Model weights are outside the archive and subject to their own terms.

Перед скачиванием материалов, предоставляемых по ITex, ознакомьтесь с [областью действия лицензий](../LICENSE_SCOPE.md) и [ITex License 1.0.0](../LICENSE.MD). Приложение на основе Sotto сохраняет права MIT. ZIP содержит исходную MIT, ITex и её SHA-256, область действия, оригинальные сторонние уведомления, `licenses/NOTICE-INDEX.json`, `licenses/native-components.json`, `licenses/model-license-inventory.json` и соответствующие исходники MPL в `licenses/sources`. Точный коммит и инструкции содержатся в `licenses/SOURCE-ACCESS.md` внутри архива. Веса моделей скачиваются отдельно на собственных лицензионных условиях.

Для сборки из публичного репозитория Typee запустите `build.cmd` после коммита изменений. Он отправляет текущий коммит, дожидается соответствующего прогона GitHub Actions, скачивает ZIP, сверяет его SHA-256 и проверяет комплект лицензионных материалов после распаковки. При непосредственной упаковке из локального Windows-билда используйте команду выше. Скрипту требуются зависимости Cargo и pnpm проекта. Для использования локальной копии точного исходного архива Eigen укажите путь к ней в переменной `TYPEE_EIGEN_SOURCE_ARCHIVE`.
