# Architecture overview

**Proposed design — teammate approval pending.**

The desktop app runs on Linux and Windows. Rust owns application state; React displays it. The Android app controls the desktop over the local network.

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

All components except the mobile app belong to the desktop. Arrows show main connections; dotted arrows show discovery. Backend components are modules of the Rust application, not separate servers.

## Specifications

| File                                              | Contents                                                |
| ------------------------------------------------- | ------------------------------------------------------- |
| [Components](components.md)                       | Responsibilities, runtimes and ADR links.               |
| [Interfaces](interfaces.md)                       | Tauri commands, events and shared rules.                |
| [Users and permissions](users-and-permissions.md) | Local accounts, admin/viewer roles and access checks.   |
| [Offline downloads](offline-downloads.md)         | Saving media locally through the Rust download manager. |
| [Main flows](flows.md)                            | Five short diagrams covering the main actions.          |
| [Open points](open-points.md)                     | Decisions and validation still needed.                  |
