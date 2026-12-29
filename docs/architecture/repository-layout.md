# Repository layout

[<-- Overview](overview.md)

**Status:** Proposed; teammate approval pending through the [pull request review](../conventions/pull-requests.md).

This is the target layout for contributor onboarding, based on the [components](components.md) and [ADR-012](../adr/012-build-and-dependency-management.md). 

## Folder tree

```text
.
├── apps/
│   ├── desktop/
│   │   ├── src/                  # React / TypeScript TV interface
│   │   ├── src-tauri/            # Tauri entry point, commands and native configuration
│   │   │   ├── src/
│   │   │   └── Cargo.toml
│   │   └── package.json
│   └── mobile/
│       ├── src/                  # React Native / TypeScript remote control
│       ├── android/              # Committed Android project and native modules
│       ├── metro.config.js       # Mobile bundler configuration
│       └── package.json
├── crates/
│   └── media-core/               # Rust services shared by desktop entry points
│       ├── src/
│       └── Cargo.toml
├── packages/                     # Shared TypeScript packages, added when needed
│   └── remote-protocol/          # Example: types used by both application clients
│       ├── src/
│       └── package.json
├── extensions/                   # Bundled Wasm extension sources and manifests
├── themes/                       # Bundled JSON theme definitions and assets
├── scripts/
│   ├── bootstrap.sh             # Linux setup
│   ├── bootstrap.ps1            # Windows setup
│   └── demo-library/            # Download/setup tooling, media manifest and licences
├── docs/
│   ├── architecture/            # Components, interfaces, flows and this layout
│   ├── adr/                     # Architecture decision records
│   ├── project_decision/        # Project decision records (existing folder name)
│   └── conventions/             # Contribution and team practices
├── .github/                     # Issue/PR templates and future CI workflows
├── package.json                 # Private workspace root and common scripts
├── pnpm-workspace.yaml          # JavaScript/TypeScript workspace membership
├── pnpm-lock.yaml               # One JavaScript dependency lockfile
├── .npmrc                       # pnpm configuration, including Metro compatibility
├── Cargo.toml                   # Rust workspace membership
└── Cargo.lock                   # One Rust dependency lockfile
```

Root documents such as `README.md`, `CONTRIBUTING.md` and `LICENSE` remain at the repository root. Generated dependencies, builds and downloaded media are omitted from the tree.

## Top-level folders

| Folder | Role |
| --- | --- |
| `apps/` | Runnable desktop and Android applications, with their platform-specific code and configuration. |
| `crates/` | Reusable Rust libraries consumed by the desktop backend and its tests. |
| `packages/` | Shared TypeScript code that works in both the desktop webview and React Native. |
| `extensions/` | Host API schemas and examples in `extensions/api/`; sources, manifests and tests for the bundled Wasm guests, separate from the Rust host. |
| `themes/` | Data-only JSON themes and their assets, as defined by [ADR-011](../adr/011-theme-definition.md). |
| `scripts/` | Bash/PowerShell setup, development helpers and demo-library tooling. |
| `docs/` | Architecture, decisions, contributor conventions and user/developer guides. |
| `.github/` | GitHub contribution templates and CI/delivery workflows. |

## Code boundaries

- `apps/desktop/src/` owns presentation. `apps/desktop/src-tauri/` wires Tauri and native integration to the Rust services, following the [interfaces](interfaces.md).
- Start with one `crates/media-core/` crate: application state, permissions, playback, persistence, scanning, downloads, metadata, the remote API and extension host are modules. Tauri commands and the remote API call the same services. Split out another crate only when a concrete reuse or dependency boundary warrants it.
- `apps/mobile/` communicates with the desktop through HTTPS/WSS; it does not embed the Rust backend. Android is the delivery target ([ADR-003](../adr/003-mobile-framework.md)).
- Add a `packages/` member only for code actually shared by the two clients, such as protocol types. Keep DOM-specific and React Native UI components in their respective apps; do not introduce a shared UI framework.
- Keep tests beside the code they exercise, using each tool's conventions (for example, Rust integration tests in a crate's `tests/` directory).
- `scripts/demo-library/` owns the downloader/setup scripts, source manifest and per-media licence/attribution records. Download media to a configured local directory outside version control. Media selection remains open in [PD-006](../project_decision/006-demo-library.md); bootstrap and metadata-cache details remain subject to [PD-004](../project_decision/004-contributor-onboarding-15-minutes.md).

## Workspaces and dependencies

Use one pnpm workspace for both applications and any shared TypeScript packages. The planned root `pnpm-workspace.yaml` is:

```yaml
packages:
  - 'apps/*'
  - 'packages/*'
```

Each member has its own `package.json` and declares its dependencies explicitly. Mark the root and internal packages `private: true`; reference shared packages with `workspace:*`. Install from the repository root and commit the single root `pnpm-lock.yaml`, without per-app lockfiles. Rust crates, themes and demo tooling are not pnpm members unless they later need their own JavaScript package.

Because the mobile app shares this workspace, [ADR-012](../adr/012-build-and-dependency-management.md) requires the following root `.npmrc` setting for Metro compatibility with pnpm:

```ini
node-linker=hoisted
```

Keep mobile bundler configuration in `apps/mobile/metro.config.js`. Validate Metro's resolution of workspace packages and React Native dependencies when scaffolding the app; the documented setting is not evidence that a mobile build has been tested.

The root Cargo workspace includes `apps/desktop/src-tauri` and `crates/*`, with a committed root `Cargo.lock`. pnpm manages frontend dependencies; Cargo builds the Rust backend and libraries. The Tauri CLI coordinates the desktop build, while React Native CLI and Gradle/Android SDK build mobile. Native dependencies such as libmpv are handled by platform setup and packaging, as described in ADR-012. Wasm guest extensions use their own target and are added to Cargo membership explicitly if authored in Rust.

## Naming rules

- Use English, lowercase `kebab-case` for new repository folders and package directories, named for their role or capability: `desktop`, `mobile`, `media-core`, `remote-protocol`. Preserve existing paths such as `docs/project_decision/` and tool-required conventions such as `src-tauri/`, `.github/` and native Android package directories.
- Give Rust packages lowercase `kebab-case` names matching their directory (`media-core`); Rust imports and module filenames use `snake_case` (`media_core`, `download_manager.rs`). The Tauri package can be named `desktop-app` because its directory name is imposed by the framework.
- Give JavaScript/TypeScript packages unique lowercase `kebab-case` names: `desktop-app`, `mobile-app`, `remote-protocol`. Shared package names match their folder; a registry scope is unnecessary for private workspace packages.
- Do not prefix folders, crates or internal packages with a product name. Keep display names and distribution identifiers (the product is named Salokino, identifier `salokino`) in application metadata; branding is governed by [PD-002](../project_decision/002-product-name-and-graphic-charter.md).
