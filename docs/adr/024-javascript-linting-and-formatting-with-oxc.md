# ADR-024: JavaScript linting and formatting with Oxc

**Status:** Accepted

## Context

ADR-013 selected ESLint + Prettier for static analysis of the React frontend and the React Native app. While implementing issue #21, the JavaScript/TypeScript tooling was switched to Oxc for speed and a single toolchain. Oxfmt is Prettier-compatible, so the existing formatting conventions can be preserved.

## Technology choices

* ESLint + Prettier (ADR-013): mature and widely used, with a large plugin ecosystem; slower, and two separate tools and configurations to maintain.
* Biome: a single Rust-based linter and formatter with one configuration; a credible alternative, but the project preferred Oxlint's broader ESLint rule coverage and Oxfmt's closer match to Prettier's output.
* Oxlint + Oxfmt: fast, one shared root configuration, ESLint-compatible rules, and Prettier-compatible JavaScript and TypeScript formatting.

## Decision

Use Oxlint + Oxfmt with one shared root configuration for the desktop frontend and the mobile app. The TypeScript compiler (`tsc --noEmit`) remains the type check. Android Lint remains Gradle-based, and Rust remains on rustfmt + Clippy.

## Consequences

- The ESLint and Prettier configurations and dependencies are removed.
- `oxlint` and `oxfmt` are pinned exactly in the root `package.json`.
- Oxfmt is pre-1.0, so its configuration and output may change between releases.
- Documentation and the lockfile are outside the format scope.
- Android Lint requires the Android SDK.
