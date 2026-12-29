# Open points

[<-- Overview](overview.md)

| Area | Still needed | Reference |
| --- | --- | --- |
| Video | Try libmpv with WebView2 on Windows, and Wayland on Linux. | [ADR-015](../adr/015-video-rendering-with-libmpv-in-tauri.md) |
| User roles | Team approval of the admin PIN, session and recovery rules. | [Users and permissions](users-and-permissions.md) |
| Extensions | Team approval of the subdomain grant, the ABI and the `settings` column; limits on Windows; checks against the real providers. | [Extension host API](extension-api.md) |
| Platform support | Discovery, credential storage and screen readers on Windows and on an Android device. | [ADR-007](../adr/007-mdns-zeroconf.md), [ADR-008](../adr/008-credential-storage-and-cryptography.md), [ADR-019](../adr/019-screen-reader-and-text-input.md) |
| Performance | Memory is over budget; nothing is measured on target hardware or Windows. | [Performance](../operations/performance.md) |
| Licences | Corresponding source of the native libraries, their notices, provider terms. | [Obligations](../legal/obligations.md) |

Delivery status of every issue is in [Delivery coverage](../coverage.md).
