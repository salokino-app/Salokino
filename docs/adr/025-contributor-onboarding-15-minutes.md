# ADR-025: Contributor onboarding: the 15-minute test

**Status:** To be defined (to discuss as a team)

## Context

An external developer clones the repository and, with the README only, must run the media center with the demo library and the tests in under 15 minutes (§03-B, p. 7). The "new arrival" is an external developer (a contributor), not an end user. Installing from a package belongs to the user documentation (§03-C, p. 9).

## Technology choices

Scope:

* The 15 minutes cover the media center, the demo library and the tests. The mobile application is only documented (launching it on an emulator).

Machine and installation:

* A. One bootstrap script per operating system (Bash and PowerShell, ADR-012), documented for Ubuntu LTS and Windows 11. It checks or installs the prerequisites (Rust through rustup, Node and pnpm, libmpv, WebKitGTK dependencies), downloads the demo library and starts the application.
* B. A devcontainer or Docker.
  * Cons: a fullscreen application with video and sound is hard to run in a container.

Main risk, the cold build of Rust and Tauri (5 to 10 minutes on a laptop), with no cache on a fresh clone. Candidate mitigations:

* A CI job that measures the end-to-end time (bootstrap, build, demo, tests) on a clean runner, from M1.
* Lean dependencies and a build profile shared between the application and the tests.
* The README states the expected time and the reference machine.

External services and demo media:

* No TMDB key is needed: the repository ships a pre-filled metadata cache. `.env.example` documents `TMDB_API_KEY`, only used to enrich new media.
* The demo script downloads light versions of the films (480p or 720p) in parallel, with checksums and a licence file.

## Decision

**A, as a proposal. To be discussed as a team.**

* TODO: agree on the bootstrap scripts, the measurement job and the expected build time.
