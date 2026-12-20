# Contributing to Typee

Thank you for helping improve the project. Please read the relevant guide in [`docs/README.md`](docs/README.md) before making a change.

## Contribution licensing / Лицензирование вкладов

Read [LICENSE_SCOPE.md](LICENSE_SCOPE.md) and the applicable licenses before submitting a contribution. Identify new original material intended for [ITex License 1.0.0](LICENSE.MD), its relevant rights holders, and the authority to grant rights. Keep the existing MIT notices and separate licenses of inherited and third-party material. For a mixed file, identify the newly licensed portions without removing original notices. The terms of a specific contribution must be clear before it is accepted.

If the project is expected to issue separate commercial permissions covering your contribution, agree with the project maintainer on the necessary rights in a separate authorization before acceptance. A pull request by itself does not assign exclusive rights or grant additional commercial licensing authority. Contributions without that separate permission may be accepted under their applicable terms, with commercial use subject to those grants. See [GitHub Terms D.6](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service#6-contributions-under-repository-license).

Перед предложением вклада ознакомьтесь с [LICENSE_SCOPE.md](LICENSE_SCOPE.md) и применимыми лицензиями. Обозначьте новый оригинальный материал, предназначенный для [ITex License 1.0.0](LICENSE.MD), соответствующих правообладателей и полномочия на предоставление прав. Сохраняйте имеющиеся MIT-уведомления и отдельные лицензии унаследованных и сторонних материалов. В смешанном файле определяйте вновь лицензируемые части с сохранением прежних уведомлений. Условия конкретного вклада должны быть определены до его принятия.

Если проекту потребуется выдавать отдельные коммерческие разрешения на ваш вклад, до его принятия согласуйте с сопровождающим проектом необходимые полномочия отдельным разрешением. Pull request сам по себе не отчуждает исключительные права и не предоставляет дополнительных полномочий коммерческого лицензирования. Вклады без отдельного разрешения могут быть приняты на применимых к ним условиях, а коммерческое использование будет зависеть от предоставленных прав. См. [условия GitHub D.6](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service#6-contributions-under-repository-license).

## Before you start

Search existing issues and pull requests first. For a substantial behavior or UI change, open an issue describing the problem and proposed direction before investing in a large patch.

Do not use public issues for security reports; see [`SECURITY.md`](SECURITY.md).

## Local setup

Prerequisites and the development loop are in [`docs/development.md`](docs/development.md); platform expectations are in [`docs/platforms.md`](docs/platforms.md).

## Required checks

The required pre-PR checks are in [`docs/testing.md`](docs/testing.md). Follow that checklist: it tracks CI and includes checks such as the per-window bundle budget.

If a check cannot run on your platform, say so in the pull request and include the relevant CI result. Changes to native behavior should be verified on the affected OS whenever possible.

## Pull requests

Use the PR template to summarize the resulting behavior and report verification results. Keep paragraphs focused on one idea; add screenshots or video for UI changes and remove that section when it does not apply.

- Keep each pull request focused and explain the user-visible effect.
- Write commit messages, PR titles, and descriptions in English.
- Add or update tests for behavior changes.
- Update the public documentation when commands, settings, supported platforms, privacy behavior, or model handling changes.
- Do not commit secrets, local databases, recordings, generated bundles, or agent/IDE state.
- Include reproduction steps and screenshots/log excerpts when they make a UI or platform issue easier to review. Redact sensitive data first.

Maintainers may ask for a smaller patch, a regression test, or a platform verification step before merging.
