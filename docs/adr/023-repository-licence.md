# ADR-023: Repository licence

**Status:** Accepted

## Context

A `LICENSE` file is required (§03-B, p. 8). libmpv is distributed under the GPL by default, and so are the common Windows builds.

## Technology choices

* A. GPL-3.0: compatible with libmpv under the GPL, Wasmtime (Apache-2.0), Tauri and React.
* B. A permissive licence such as MIT.
  * Cons: only workable with a libmpv built under the LGPL, which complicates packaging.

## Decision

**A. GPL-3.0.**

## Consequences

* Distributed binaries must come with their corresponding source, which is not yet arranged for the native libraries ([Obligations](../legal/obligations.md)).
* Contributions and dependencies must be compatible with GPL-3.0.
