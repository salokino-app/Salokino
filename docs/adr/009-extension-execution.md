# ADR-009: Extension execution technology

**Status:** Accepted

## Context

The team must create its own extension format, API, loading, permissions, and lifecycle. Extensions must be isolated and resource-limited; existing browser/framework extension systems do not satisfy the brief (§02-E, pp. 4-5).

## Technology choices

* A. WebAssembly with Wasmtime: guest-memory isolation, explicit host imports, and execution controls; requires a Wasm-compatible extension toolchain and a project-owned host API.
* B. Lua in isolated worker processes: scripting-based authoring; exposed libraries, host permissions, CPU use, and memory use need explicit restrictions.
* C. JavaScript in isolated worker processes: scripting-based authoring; the runtime must expose only permitted capabilities and enforce resource limits.
* D. Native extensions in OS-sandboxed worker processes: allows native code; requires substantial platform-specific sandboxing and resource controls. A separate process alone is insufficient.

## Decision

**A. WebAssembly with Wasmtime.**

* Extensions run in isolated guest memory and can only call the host functions we expose, which gives us a permission system.
* Wasmtime can limit execution and memory, which covers the resource-limit requirement.
* Wasmtime is a Rust library, so it fits directly in the Rust core (ADR-001).

## Consequences

* Guests must be compiled to WebAssembly and follow a small hand-written ABI and JSON messages.
* Wasmtime adds to the build time and binary size.
