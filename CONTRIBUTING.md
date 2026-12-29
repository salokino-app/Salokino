# Contributing

## Pick an issue

1. Check the repository's GitHub Projects board. Help review or unblock existing work before starting more.
2. Pick the highest-priority unassigned issue in **Ready**. Read its goal, acceptance criteria and dependencies.
3. Assign yourself and move it to **In progress** when capacity is available: at most three issues in progress across the team, one per person.

## Make a contribution

* Follow the [branch convention](docs/conventions/branches.md): start from the latest `main` and use `<type>/<issue-number>-<short-description>`.
* Follow the [commit convention](docs/conventions/commits.md): use `<type>(<scope>): <short description>`; the scope is optional.
* Follow the [pull request convention](docs/conventions/pull-requests.md): link the issue, explain the change and checks, and get approval from another teammate.
* Follow the [Scrumban convention](docs/conventions/scrumban.md) for status changes, work limits and blockers.
* The [delivered extensions](extensions/) are WebAssembly guests: the tests build and package them, which needs the `wasm32-unknown-unknown` target (`rust-toolchain.toml` installs it with rustup). `pnpm extensions:package` writes their packages and catalogue to `extensions/dist/`.
* Run `pnpm lint` and `pnpm test` before opening a pull request; use `pnpm format` to fix formatting.
* Record user-facing changes in the [changelog](CHANGELOG.md#maintaining-release-notes) in the same pull request.
* Follow the [code of conduct](CODE_OF_CONDUCT.md) and use its private reporting process for conduct concerns.

Disclose AI use according to the [AI usage convention](docs/conventions/ai-usage.md).
