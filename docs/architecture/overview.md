# Architecture overview

The desktop app runs on Linux and Windows.

Rust: manages application state

React: UI

Android: application remote

```mermaid
flowchart LR
    UI[React interface] <-->|Tauri| CORE[Rust core]
    PHONE[Mobile app] <-->|HTTPS / WSS| API[Remote-control API server]
    PHONE -.->|Discover| MDNS[mDNS discovery]
    MDNS -.-> API
    API <--> CORE
    CORE --> MPV[libmpv]
    CORE --> DB[(SQLite)]
    CORE --> SCAN[Library scanner]
    CORE --> DOWNLOAD[Download manager]
    CORE --> META[Metadata services]
    CORE --> EXT[Extension host / Wasmtime]
```

Dotted arrows signify "discovery".
"Rust core" encompass all of the backend components as different modules.
All but the "Mobile App" are part of the desktop app.

## Specifications

| File                                              | Contents                                                    |
| ------------------------------------------------- | ----------------------------------------------------------- |
| [Components](components.md)                       | Responsibilities, runtimes and ADR links.                   |
| [How it works](implementation.md)                 | The delivered features and where their code is.             |
| [Database schema](database.md)                    | Tables, fields and migrations as implemented.               |
| [Repository layout](repository-layout.md)         | Folder roles, workspace boundaries and naming rules.        |
| [Interfaces](interfaces.md)                       | Tauri commands, events and shared rules.                    |
| [Remote control API](api-reference.md)            | HTTPS commands, WebSocket events and curl examples.         |
| [Users and permissions](users-and-permissions.md) | Local accounts, admin/viewer roles and access checks.       |
| [Data model: users](data-model-users.md)          | Profiles, progress, parental control, devices and settings. |
| [Data model: library](data-model-library.md)      | Sources, files, media, scanning, caches, search and fields. |
| [Offline downloads](offline-downloads.md)         | Saving media locally through the Rust download manager.     |
| [Extension package](extension-package.md)         | Manifest, permissions, ZIP layout and local catalogue.      |
| [Extension host API](extension-api.md)            | Entry points, host calls, permission mapping and limits.    |
| [Main flows](flows.md)                            | Diagrams covering the main actions.                         |
| [Open points](open-points.md)                     | Decisions and validation that needs to be resolved.         |
