# Technology ADR choices

**Status:** ADR-001 to ADR-019, ADR-022 to ADR-024 and ADR-026 to ADR-029 are accepted. ADR-020, ADR-021, ADR-025 and ADR-030 are still to be defined. ADR-018 and ADR-026 are accepted but their limits and budgets are still to be defined. Other open points: the Rust server framework (ADR-006) and the mobile end-to-end tool (ADR-013).

Contexts refer to the project brief (`EpiKodi_FR.pdf`). ADR-001 to ADR-014 come from the wiki; ADR-015 to ADR-030 record the decisions taken while reading the brief against them. Options are unranked; choices that depend on another ADR remain conditional.

| ADR | Title | Status | Decision |
|-----|-------|--------|----------|
| [001](001-desktop-framework.md) | Desktop framework and target operating systems | Accepted | Rust with Tauri and a React frontend; Linux + Windows |
| [002](002-media-playback-engine.md) | Media playback engine | Accepted | libmpv |
| [003](003-mobile-framework.md) | Mobile framework and target platform | Accepted | React Native with TypeScript; Android |
| [004](004-local-persistence.md) | Local persistence technology | Accepted | SQLite (WAL, FTS5) |
| [005](005-network-media-source-protocol.md) | Network media-source protocol | Accepted | SMB (SMB2/3) |
| [006](006-remote-control-transport.md) | Remote-control transport and server technology | Accepted | HTTPS with JSON commands and secure WebSocket events. Open: Rust server framework (axum, actix-web or warp) |
| [007](007-mdns-zeroconf.md) | mDNS/Zeroconf implementation | Accepted | Platform-native services: Avahi (Linux), Windows DNS-SD APIs, Android NsdManager |
| [008](008-credential-storage-and-cryptography.md) | Credential storage and cryptography libraries | Accepted | `keyring` crate with an encrypted-vault fallback; RustCrypto crates (`argon2`, `chacha20poly1305`, `rand`) |
| [009](009-extension-execution.md) | Extension execution technology | Accepted | WebAssembly with Wasmtime |
| [010](010-media-recognition-and-metadata.md) | Media recognition and metadata technologies | Accepted | Own regex rules, `lofty`, `rss` crate; TMDB, MusicBrainz, Cover Art Archive |
| [011](011-theme-definition.md) | Theme-definition technology | Accepted | JSON theme definitions validated with a JSON Schema |
| [012](012-build-and-dependency-management.md) | Build and dependency-management tools | Accepted | Cargo + pnpm (Tauri CLI); React Native CLI + Gradle / Android SDK; Bash + PowerShell bootstrap scripts |
| [013](013-testing-and-quality-tools.md) | Testing and quality tools | Accepted | Rust test framework + wiremock; Vitest; Jest; Orca / NVDA / TalkBack; rustfmt, Clippy, ESLint, Prettier, tsc. Open: mobile end-to-end tool (Detox or Maestro) |
| [014](014-ci-and-package-delivery.md) | CI and package-delivery technologies | Accepted | GitHub Actions; AppImage; NSIS; Android APK |
| [015](015-video-rendering-with-libmpv-in-tauri.md) | Video rendering with libmpv inside Tauri | Accepted (validation spike pending) | Native libmpv surface under a transparent webview; fallback: separate mpv window |
| [016](016-send-to-tv.md) | Send to TV: links and music from the phone | Accepted | Direct media URLs only; music uploaded through the API; paste-a-link field |
| [017](017-profiles-resume-and-parental-control.md) | Profiles, playback resume and parental control | Accepted | Netflix-like profile picker with optional PIN; progress per profile; TMDB certifications |
| [018](018-extension-system-design.md) | Extension system: widgets, permissions, limits and packaging | Accepted; limits to be defined | Declarative JSON widgets; fixed permission set; zip package with a local catalog |
| [019](019-delivered-extensions.md) | Delivered extensions | Accepted | Internet Archive catalog; TVmaze; sleep timer |
| [020](020-product-name-and-graphic-charter.md) | Product name and graphic charter | To be defined | Deferred until after the organization and the backlog |
| [021](021-themes.md) | Themes | To be defined | Two themes with a starting proposal; defined through backlog tasks |
| [022](022-screen-reader-and-text-input.md) | Screen reader and text input without a mouse | Accepted | System screen readers; on-screen keyboard; optional typing from the phone |
| [023](023-network-share-discovery-and-failures.md) | Network share discovery and failure handling | Accepted | Manual SMB source mandatory; mDNS detection best effort; explicit source states and delays |
| [024](024-lyrics-source.md) | Lyrics source | Accepted | Audio tags and sidecar `.lrc` files only |
| [025](025-contributor-onboarding-15-minutes.md) | Contributor onboarding: the 15-minute test | To be defined (to discuss as a team) | Bootstrap script per OS; CI measurement; pre-filled metadata cache; compile time not counted |
| [026](026-performance-measurement.md) | Performance measurement | Accepted; budgets to be defined | Local indexing measured separately from enrichment; synthetic 1,000-file library |
| [027](027-repository-licence.md) | Repository licence | Accepted | GPL-3.0 |
| [028](028-documentation-and-interface-language.md) | Documentation and interface language | Accepted | English everywhere; i18n-ready interface |
| [029](029-single-command-test-entry-point.md) | Single-command test entry point | Accepted | `pnpm test` at the repository root |
| [030](030-demo-library.md) | Demo library | To be defined | Freely licensed media, chosen through a backlog task |
