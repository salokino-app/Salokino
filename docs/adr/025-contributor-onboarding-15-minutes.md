# ADR-025: Contributor onboarding: the 15-minute test

**Status:** To be defined (to discuss as a team)

## Context

An external developer clones the repository and, with the README only, must run the media center with the demo library and the tests in under 15 minutes (§03-B, p. 7). The "new arrival" is an external developer (a contributor), not an end user. Installing from a package belongs to the user documentation (§03-C, p. 9).

## Technology choices

Scope:

* The 15 minutes cover the media center, the demo library and the tests. The mobile application is only documented (launching it on an emulator).
* Compile time is not counted in the 15 minutes. This is the team's reading of the brief, which does not mention build time. The 15 minutes measure what the contributor does: installing the prerequisites, downloading the demo library, launching the media center and running the tests (the compilation these steps trigger is not counted).

Machine and installation:

* A. One bootstrap script per operating system (Bash and PowerShell, ADR-012), documented for Ubuntu LTS and Windows 11. It checks or installs the prerequisites (Rust through rustup, Node and pnpm, libmpv, WebKitGTK dependencies), downloads the demo library and starts the application.
* B. A devcontainer or Docker.
  * Cons: a fullscreen application with video and sound is hard to run in a container.

The cold build of Rust and Tauri (5 to 10 minutes on a laptop, with no cache on a fresh clone) is not counted in the 15 minutes, but it must stay reasonable and be stated. Candidate measures:

* A CI job on a clean runner that measures the hands-on time (bootstrap, demo download, launch, tests) and reports the build time separately, from M1.
* Lean dependencies and a build profile shared between the application and the tests, to keep the build time down.
* The README states the expected build time and the reference machine.

External services and demo media:

* No TMDB key is needed: the repository ships a pre-filled metadata cache. `.env.example` documents `TMDB_API_KEY`, only used to enrich new media.
* The demo script downloads light versions of the films (480p or 720p) in parallel, with checksums and a licence file.

## Decision

**A, as a proposal. To be discussed as a team.**

* Compile time is excluded from the 15 minutes; the README states it separately.
* TODO: agree on the bootstrap scripts, the measurement job and the expected build time.
