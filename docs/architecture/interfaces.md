# Interfaces

[<-- Overview](overview.md)

React owns presentation state, such as focus and open panels. Rust owns the library, active profile, queue and playback state ([ADR-001](../adr/001-desktop-framework.md), [ADR-017](../adr/017-profiles-resume-and-parental-control.md)).

## Tauri boundary

| Direction      | Mechanism         | Examples                                                                                                                            |
| -------------- | ----------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| React --> Rust | Commands          | Query library, play/seek, update watchlist, select profile, authenticate, manage users, scan source, pair phone, install extension. |
| React --> Rust | Download commands | Start, cancel, retry or remove a download; query downloads and disk usage.                                                          |
| Rust --> React | Command results   | Library data, current state, errors or a background job ID.                                                                         |
| Rust --> React | Events            | Playback changes, scan/download progress and completion, source status, pairing status, extension updates and navigation requests.  |

Commands carry structured data such as media IDs and seek positions. Long tasks report progress through events: scans as `library-scan` per source, downloads as `downloads-changed`. The command list is the handler registration in [`lib.rs`](../../apps/desktop/src-tauri/src/lib.rs), and the typed wrappers in [`apps/desktop/src/api/`](../../apps/desktop/src/api/) give their payloads.

[Architecture > Downloads](offline-downloads.md) carry job status and byte counts across this boundary.

## Shared rules

- Desktop and remote commands use the same Rust services, [account permission checks](users-and-permissions.md) and profile restrictions ([ADR-017](../adr/017-profiles-resume-and-parental-control.md)).
- Remote commands use authenticated HTTPS, and state updates use authenticated WSS. Clients fetch current state after reconnecting. [Remote control API reference](api-reference.md) · [ADR-006](../adr/006-remote-control-transport.md)
- Remote navigation becomes an event handled by React's focus model ([ADR-019](../adr/019-screen-reader-and-text-input.md)).
- Rust handles database access and credential storage. Entered passwords/PINs go only to their dedicated command, never into events or logs ([ADR-004](../adr/004-local-persistence.md), [ADR-008](../adr/008-credential-storage-and-cryptography.md)).
- libmpv renders video natively; video frames do not pass through Tauri commands or events ([ADR-015](../adr/015-video-rendering-with-libmpv-in-tauri.md)).
- Extensions use permission-checked host functions; React renders their declarative widgets ([ADR-018](../adr/018-extension-system-design.md)).
