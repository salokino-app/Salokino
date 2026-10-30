# ADR-029: Single-command test entry point

**Status:** Accepted

## Context

The tests must run with a single command (§03-B, p. 8) and without any connection, with external APIs mocked. ADR-013 covers the Rust core, the desktop frontend and the mobile application.

## Technology choices

* A. `pnpm test` at the repository root, chaining `cargo test`, Vitest and Jest.
  * Pros: works the same on Linux and Windows; no extra tool.
* B. A Makefile or a task runner such as `just`.
  * Cons: an extra tool to install, with friction on Windows.

## Decision

**A.**

* `pnpm test` at the root runs the Rust, desktop frontend and mobile tests offline.
* Each component also keeps its own test command.
