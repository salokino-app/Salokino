# Interfaces

[← Overview](overview.md)

React owns presentation state, such as focus and open panels. Rust owns the library, active profile, queue and playback state ([ADR-001](../adr/001-desktop-framework.md), [ADR-017](../adr/017-profiles-resume-and-parental-control.md)).

## Tauri boundary

| Direction | Mechanism | Examples |
|---|---|---|
| React → Rust | Commands | Query library, play/seek, select profile, scan source, pair phone, install extension. |
| Rust → React | Command results | Library data, current state, errors or a background job ID. |
| Rust → React | Events | Playback changes, scan progress, source status, pairing status, extension updates and navigation requests. |

Commands carry structured data such as media IDs and seek positions. Long tasks return a job ID and report progress through events. Exact command names and payloads remain to be defined.

## Shared rules

- Desktop and remote commands use the same Rust services and profile checks ([ADR-017](../adr/017-profiles-resume-and-parental-control.md)).
- Remote commands use authenticated HTTPS; state updates use authenticated WSS. Clients fetch current state after reconnecting ([ADR-006](../adr/006-remote-control-transport.md)).
- Remote navigation becomes an event handled by React's focus model ([ADR-019](../adr/019-screen-reader-and-text-input.md)).
- Rust handles database access and credential storage. Entered passwords/PINs go only to their dedicated command, never into events or logs ([ADR-004](../adr/004-local-persistence.md), [ADR-008](../adr/008-credential-storage-and-cryptography.md)).
- libmpv renders video natively; video frames do not pass through Tauri commands or events ([ADR-015](../adr/015-video-rendering-with-libmpv-in-tauri.md)).
- Extensions use permission-checked host functions; React renders their declarative widgets ([ADR-018](../adr/018-extension-system-design.md)).
