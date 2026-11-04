# Open points

[← Overview](overview.md)

| Area | Still needed | Reference |
|---|---|---|
| Video | Validate libmpv beneath the webview on Linux and Windows. | [ADR-015](../adr/015-video-rendering-with-libmpv-in-tauri.md) |
| SMB | Select the client and validate reads and seeking. | [ADR-005](../adr/005-network-media-source-protocol.md) |
| Remote API | Select the server framework and define request/event payloads. | [ADR-006](../adr/006-remote-control-transport.md) |
| Pairing | Define initial certificate trust, pairing proof and token lifecycle. | [ADR-006](../adr/006-remote-control-transport.md), [ADR-008](../adr/008-credential-storage-and-cryptography.md) |
| User roles | Review the extension to ADR-017; define first-admin setup, authentication, session expiry and recovery. | [Users and permissions](users-and-permissions.md) |
| Offline downloads | Define job schema, source capabilities, completion checks, storage limits and cleanup after interruptions. | [Offline downloads](offline-downloads.md) |
| Data and Tauri | Define schema, migrations and command/event payloads. | [ADR-001](../adr/001-desktop-framework.md), [ADR-004](../adr/004-local-persistence.md) |
| Extensions | Define the host API and validate resource limits. | [ADR-018](../adr/018-extension-system-design.md) |
| Platform support | Validate native discovery, secure storage and screen-reader support. | [ADR-007](../adr/007-mdns-zeroconf.md), [ADR-008](../adr/008-credential-storage-and-cryptography.md), [ADR-019](../adr/019-screen-reader-and-text-input.md) |
| Performance | Measure scanning, UI responsiveness and memory use. | [ADR-022](../adr/022-performance-measurement.md) |
