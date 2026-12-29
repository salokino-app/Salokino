# Contributing

## Pick an issue

1. Check the repository's GitHub Projects board. Help review or unblock existing work before starting more.
2. Pick the highest-priority unassigned issue in **Ready**. Read its goal, acceptance criteria and dependencies.
3. Assign yourself and move it to **In progress** when capacity is available: at most three issues in progress across the team, one per person.

## Set up your checkout

Before the first lint or test run, run the bootstrap once from the repository root. It installs missing prerequisites for your environment by default, then installs the locked dependencies:

* Linux (with `apt`, `dnf`, `pacman` or `zypper`): `./scripts/bootstrap.sh`
* Windows 11: `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\bootstrap.ps1`

Android tools are included by default; use `--skip-android` (`-SkipAndroid`) for desktop-only work. The `--skip-packages`, `--skip-libmpv`, `--skip-node`, `--skip-pnpm` and `--skip-rust` options skip individual parts; PowerShell uses `-SkipPackages`, `-SkipLibmpv`, `-SkipNode`, `-SkipPnpm` and `-SkipRust`.

`--check` (`-Check`) installs nothing.

The scripts are safe to re-run.

See the [quick start](README.md#quick-start) and [manual prerequisites](README.md#manual-prerequisites).

## Make a contribution

* Follow the [branch convention](docs/conventions/branches.md): start from the latest `main` and use `<type>/<issue-number>-<short-description>`.
* Follow the [commit convention](docs/conventions/commits.md): use `<type>(<scope>): <short description>`; the scope is optional.
* Follow the [pull request convention](docs/conventions/pull-requests.md): link the issue, explain the change and checks, and get approval from another teammate.
* Follow the [Scrumban convention](docs/conventions/scrumban.md) for status changes, work limits and blockers.
* The [delivered extensions](extensions/) are WebAssembly guests: the tests build and package them, which needs the `wasm32-unknown-unknown` target (`rust-toolchain.toml` installs it with rustup). `pnpm extensions:package` writes their packages and catalogue to `extensions/dist/`. To write one, follow the [extension guide](docs/guides/extension-development.md).
* Run `pnpm lint` and `pnpm test` before opening a pull request; use `pnpm format` to fix formatting.
* Record user-facing changes in the [changelog](CHANGELOG.md#maintaining-release-notes) in the same pull request.
* Follow the [code of conduct](CODE_OF_CONDUCT.md) and use its private reporting process for conduct concerns.

Disclose AI use according to the [AI usage convention](docs/conventions/ai-usage.md).
