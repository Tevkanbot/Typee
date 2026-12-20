# Documentation

This is the public documentation index for Sotto. Start with the guides below; dated plans, design drafts, and handoff notes are kept outside this navigation path because they describe historical implementation work rather than the current product contract.

## Using Sotto

- [First launch](onboarding.md) — introduction, model download, skip and resume.
- [Platform support](platforms.md) — supported, experimental, and CI-only targets.
- [Models](models.md) — local model families, storage, and platform limits.
- [NPU acceleration](npu-acceleration.md) — Windows AMD XDNA 2 experiments, local correction settings and runtime preparation.
- [Portable version](portable.md) — the Windows ZIP that keeps its data next to the executable.
- [Overlay appearance](overlay.md) — shape, colors, size, placement and cancellation.
- [Dictionaries](dictionaries.md) — inspect, create and enable term sets, and manage the verbal tics the cleanup removes.
- [Command line](cli.md) — query retained dictations, test dictionary changes and prepare JSON imports with `sotto`.
- [Numbers and punctuation](dictation-formatting.md) — format Russian measurements, dimensions and formulas, and control punctuation.
- [Privacy](privacy.md) — telemetry, optional cloud providers, and network data flow.
- [Verifying a download](verifying-downloads.md) — checksums, the update signature, and how to open a build that is not signed by a publisher.
- [Troubleshooting](troubleshooting.md) — common installation and runtime issues.

## Contributing

- [Development](development.md) — prerequisites and a local development loop.
- [Windows setup](windows-setup.md) — custom installer preview, packaging and verification.
- [Installer design](installer-design.md) — the Windows setup application and the macOS disk image layout.
- [Browser UI testing](ui-testing.md) — Python/Playwright setup, isolation, coverage boundaries, and artifacts.
- [Testing](testing.md) — checks expected before opening a pull request.
- [Releasing](releasing.md) — contributor-facing release overview.
- [Release process](RELEASE.md) — the maintainer's step-by-step runbook: signing, updater keys, asset order, rollback.
- [Benchmarks](benchmarks.md) — performance measurements and regression budgets.
- [Local speech evaluation](speech-evaluation.md) — isolated audio/text runs, scoring, annotation and development/holdout policy.

## Project context

- [ITex License 1.0.0](../LICENSE.MD), [licensing scope](../LICENSE_SCOPE.md) — binding terms for designated contributions and preserved upstream rights, English and Russian. / Применимые условия для обозначенных вкладов и сохранение исходных прав.
- [Licensing review (EN)](LICENSING_REVIEW.en.md) · [Правовой анализ (RU)](LICENSING_REVIEW.md) · [Red-team verification / Проверка](LICENSING_REDTEAM.md).
- [Model licensing evidence / Сведения о лицензиях моделей](licenses/model-license-sources.json), including the exact file inventory generated with each portable build. / В каждой portable-сборке формируется точный реестр файлов.

- [Architecture](architecture.md) — stable high-level boundaries and data flow.
- [Telemetry](telemetry.md) — the event contract, the disable switch and deployment controls; the user-facing summary is in Privacy.
- [Dictionary design](dictionary-design.md) — decision rationale, limits, and possible extensions; current behavior is in the dictionaries guide.

If a document here disagrees with the executable CI configuration or the application UI, open an issue with the discrepancy and include the relevant platform and version.
