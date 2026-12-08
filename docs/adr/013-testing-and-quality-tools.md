# ADR-013: Testing and quality tools

**Status:** Accepted

**Note:** The JavaScript static-analysis choice (ESLint + Prettier) is superseded by [ADR-024](024-javascript-linting-and-formatting-with-oxc.md).

## Context

The brief requires desktop, extension, API, and mobile tests that run without external API access, plus accessibility checks and performance measurements (§03-A/B, pp. 7-8).

## Technology choices

**Desktop/core test options:** with ADR-001 decided, the core uses option C and the React frontend uses option D. Options A (Qt Test) and B (Catch2 or GoogleTest) no longer apply.

* C. Rust's test framework: Rust unit and integration tests; UI testing requires additional tooling.
  * Covers library scanning, the remote-control API, the extension host and playback logic. HTTP mocks (for example the `wiremock` crate) replace external services.
* D. Vitest or Jest: TypeScript/JavaScript tests; native playback and desktop integration need additional checks.
  * Vitest: native to Vite, which Tauri's frontend templates use; fast, with a Jest-compatible API.
  * Jest: the default in React Native, so one tool for the desktop frontend and the mobile app.
  * Both work with React Testing Library for components.
* End-to-end: Tauri supports WebDriver testing through `tauri-driver` on Linux and Windows, but not on macOS (see the open point in ADR-001).

**Mobile test options:** ADR-003 chose React Native.

* Jest with React Native Testing Library: unit and component tests; included in the default template.
* Detox or Maestro: end-to-end tests on an emulator or simulator. Detox is written in JavaScript and synchronizes with the app; Maestro uses simple YAML flows.

**Accessibility tools by target:** Orca on Linux, NVDA on Windows, VoiceOver on Apple platforms, and TalkBack/Accessibility Scanner on Android.

* Orca always applies; the others depend on the open points in ADR-001 and ADR-003.
* Automated checks with axe-core (for example `jest-axe` or `vitest-axe`) can complement manual screen-reader tests on the React frontend.

**Static-analysis options by stack:** clang-format/clang-tidy, qmllint, rustfmt/Clippy, ESLint/Prettier, or native mobile lint tools.

* With the chosen stack: rustfmt and Clippy for Rust; ESLint, Prettier and the TypeScript compiler (`tsc --noEmit`) for the React frontend and the React Native app; Android Lint or Xcode's analyzer for native module code. clang-format/clang-tidy and qmllint no longer apply.

## Decision

| Area | Choice |
|------|--------|
| Rust core | Rust's built-in test framework, with HTTP mocks (`wiremock`) instead of external services |
| Desktop frontend | Vitest + React Testing Library |
| Mobile app | Jest + React Native Testing Library |
| Accessibility | Orca (Linux), NVDA (Windows), TalkBack / Accessibility Scanner (Android) |
| Static analysis | rustfmt + Clippy, Oxlint + Oxfmt + `tsc --noEmit`, Android Lint |

* Vitest: native to Vite, which Tauri's frontend templates use; fast, with a Jest-compatible API.
* Jest + RNTL: already included in the React Native template.

**Open point:** mobile end-to-end tool (Detox or Maestro) is not decided yet.
