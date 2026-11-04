# Components

[← Overview](overview.md)

These are logical components; their internal APIs remain to be defined.

| Component | Language / runtime | Responsibility | References |
|---|---|---|---|
| React interface | TypeScript / React / Tauri webview | Displays the TV interface and sends user actions to Rust. | [001](../adr/001-desktop-framework.md), [011](../adr/011-theme-definition.md), [019](../adr/019-screen-reader-and-text-input.md) |
| Rust core | Rust / Tauri | Owns application state and enforces account permissions, profile restrictions and playback rules. | [ADR-001](../adr/001-desktop-framework.md), [ADR-017](../adr/017-profiles-resume-and-parental-control.md), [User roles](users-and-permissions.md) |
| libmpv | Native library / C API | Plays media and renders video beneath the React interface. | [002](../adr/002-media-playback-engine.md), [015](../adr/015-video-rendering-with-libmpv-in-tauri.md) |
| SQLite | Embedded SQLite / SQL | Stores library metadata, accounts, roles, download records and each profile's watchlist, playlists and progress. | [ADR-004](../adr/004-local-persistence.md), [User roles](users-and-permissions.md), [Downloads](offline-downloads.md) |
| Download manager | Rust / core module | Downloads permitted media to managed local files and tracks progress, failures and storage usage. | [Downloads](offline-downloads.md), [ADR-004](../adr/004-local-persistence.md), [ADR-005](../adr/005-network-media-source-protocol.md) |
| Library scanner | Rust / `regex` / `lofty` | Indexes local and SMB files using filenames and audio tags. | [005](../adr/005-network-media-source-protocol.md), [010](../adr/010-media-recognition-and-metadata.md), [020](../adr/020-network-share-discovery-and-failures.md) |
| Metadata services | Rust / HTTP clients / `rss` | Fetches metadata, artwork and podcast feeds and caches results locally. | [010](../adr/010-media-recognition-and-metadata.md) |
| Extension host | Rust / Wasmtime / Wasm guests | Runs extensions with controlled permissions, resources and lifecycle. | [ADR-009](../adr/009-extension-execution.md), [ADR-018](../adr/018-extension-system-design.md) |
| Remote-control API server | Rust / HTTPS / WSS | Authenticates phones, forwards commands and publishes state changes. | [006](../adr/006-remote-control-transport.md), [008](../adr/008-credential-storage-and-cryptography.md) |
| mDNS discovery | Avahi / Windows DNS-SD / Android NsdManager | Lets the phone find the desktop API on the local network. | [007](../adr/007-mdns-zeroconf.md) |
| Mobile app | TypeScript / React Native / Android | Provides remote controls and sends media to the desktop. | [003](../adr/003-mobile-framework.md), [016](../adr/016-send-to-tv.md) |

Metadata clients use TMDB, MusicBrainz, Cover Art Archive and publisher RSS feeds as described in [ADR-010](../adr/010-media-recognition-and-metadata.md).
