# Architecture decisions

Architecture decision records (ADRs) describe the technical choices for the desktop application, mobile remote and shared services. Product, design and contributor-workflow choices are listed in [Project decisions](../project_decision/README.md).

Contexts refer to the project brief. Options are unranked; choices that depend on another ADR remain conditional.

All 24 ADRs are accepted. The video-rendering validation spike (ADR-015), extension limits (ADR-018) and performance budgets (ADR-022) remain open. The Rust server framework (ADR-006) and mobile end-to-end tool (ADR-013) still need to be selected. See [Open work](../todo.md) for follow-up tasks.

| ADR | Title | Status | Decision |
|-----|-------|--------|----------|
| [ADR-001](001-desktop-framework.md) | Desktop framework and target operating systems | Accepted | Rust with Tauri and a React frontend; Linux + Windows |
| [ADR-002](002-media-playback-engine.md) | Media playback engine | Accepted | libmpv |
| [ADR-003](003-mobile-framework.md) | Mobile framework and target platform | Accepted | React Native with TypeScript; Android |
| [ADR-004](004-local-persistence.md) | Local persistence technology | Accepted | SQLite (WAL, FTS5) |
| [ADR-005](005-network-media-source-protocol.md) | Network media-source protocol | Accepted | SMB2/3 via `smb` and libmpv stream callbacks |
| [ADR-006](006-remote-control-transport.md) | Remote-control transport and server technology | Accepted | HTTPS with JSON commands and secure WebSocket events. Open: Rust server framework (axum, actix-web or warp) |
| [ADR-007](007-mdns-zeroconf.md) | mDNS/Zeroconf implementation | Accepted | Platform-native services: Avahi (Linux), Windows DNS-SD APIs, Android NsdManager |
| [ADR-008](008-credential-storage-and-cryptography.md) | Credential storage and cryptography libraries | Accepted | `keyring` crate with an encrypted-vault fallback; RustCrypto crates (`argon2`, `chacha20poly1305`, `rand`) |
| [ADR-009](009-extension-execution.md) | Extension execution technology | Accepted | WebAssembly with Wasmtime |
| [ADR-010](010-media-recognition-and-metadata.md) | Media recognition and metadata technologies | Accepted | Own regex rules, `lofty`, `rss` crate; TMDB, MusicBrainz, Cover Art Archive |
| [ADR-011](011-theme-definition.md) | Theme-definition technology | Accepted | JSON theme definitions validated with a JSON Schema |
| [ADR-012](012-build-and-dependency-management.md) | Build and dependency-management tools | Accepted | Cargo + pnpm (Tauri CLI); React Native CLI + Gradle / Android SDK; Bash + PowerShell bootstrap scripts |
| [ADR-013](013-testing-and-quality-tools.md) | Testing and quality tools | Accepted | Rust test framework + wiremock; Vitest; Jest; Orca / NVDA / TalkBack; rustfmt, Clippy, Oxlint + Oxfmt (ADR-024), tsc. Open: mobile end-to-end tool (Detox or Maestro) |
| [ADR-014](014-ci-and-package-delivery.md) | CI and package-delivery technologies | Accepted | GitHub Actions; AppImage; NSIS; Android APK |
| [ADR-015](015-video-rendering-with-libmpv-in-tauri.md) | Video rendering with libmpv inside Tauri | Accepted (validation spike pending) | Native libmpv surface under a transparent webview; fallback: separate mpv window |
| [ADR-016](016-send-to-tv.md) | Send to TV: links and music from the phone | Accepted | Direct media URLs only; music uploaded through the API; paste-a-link field |
| [ADR-017](017-profiles-resume-and-parental-control.md) | Profiles, playback resume and parental control | Accepted | Netflix-like profile picker with optional PIN; progress per profile; TMDB certifications |
| [ADR-018](018-extension-system-design.md) | Extension system: widgets, permissions, limits and packaging | Accepted; limits to be defined | Declarative JSON widgets; fixed permission set; zip package with a local catalog |
| [ADR-019](019-screen-reader-and-text-input.md) | Screen reader and text input without a mouse | Accepted | System screen readers; on-screen keyboard; optional typing from the phone |
| [ADR-020](020-network-share-discovery-and-failures.md) | Network share discovery and failure handling | Accepted | Manual SMB source mandatory; mDNS detection best effort; explicit source states and delays |
| [ADR-021](021-lyrics-source.md) | Lyrics source | Accepted | Audio tags and sidecar `.lrc` files only |
| [ADR-022](022-performance-measurement.md) | Performance measurement | Accepted; budgets to be defined | Local indexing measured separately from enrichment; synthetic 1,000-file library |
| [ADR-023](023-repository-licence.md) | Repository licence | Accepted | GPL-3.0 |
| [ADR-024](024-javascript-linting-and-formatting-with-oxc.md) | JavaScript linting and formatting with Oxc | Accepted | Oxlint + Oxfmt with one root configuration shared by desktop and mobile; `tsc --noEmit`; Android Lint via Gradle |
