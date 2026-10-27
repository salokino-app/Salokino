# EpiKodi — Décisions de projet et notes du wiki (brouillon pour relecture)

> Brouillon de travail soumis à la relecture de l'équipe. Il sera traduit en anglais et réorganisé dans `/docs` à la fin du projet (voir TODO-2).
> Contenu du wiki repris tel quel (en anglais).
> **Contenu du wiki reçu :** sidebar, conventions (Branches, Commits, Pull requests), Scrumban, index des ADR, ADR-001 à ADR-014.
> **Pas encore reçue :** page Home.
> **Aussi dans ce fichier :** le brief PDF a été lu en entier ; les 14 points de clarification sont traités dans le « Journal des questions » (fin du fichier).

---

## TODO à revoir une fois les décisions validées

- [ ] **TODO-1 Branding** : nom du produit, nom du dépôt, mini-charte graphique (1 à 2 pages). Impacte `_epikodi._tcp` (ADR-007), l'identifiant Tauri, l'`applicationId` Android et les noms de paquets. *(journal 1 et 8)*
- [ ] **TODO-2 Documentation** : migrer le wiki vers `/docs`, tout en anglais, ajouter une section « Consequences » à chaque ADR, corriger les incohérences relevées (ADR-013 renvoie à un point ouvert de l'ADR-001 qui est tranché ; ADR-012 et ADR-014 gardent des options macOS/iOS). *(journal 3 et 14)*
- [ ] **TODO-3 Extensions** : seuils d'arrêt (5 s par appel, 64 Mo de mémoire, 10 Mo de stockage, 3 échecs consécutifs) à ajuster après mesures. Label `à définir`. *(journal 7)*
- [ ] **TODO-4 Thèmes** : définir les deux thèmes (le thème par défaut est l'un des deux) via des tâches du backlog. *(journal 8)*
- [ ] **TODO-5 Test des 15 minutes** : à voir en équipe (bootstrap par OS, temps de compilation à froid, cache de métadonnées de démo). *(journal 12)*
- [ ] **TODO-6 Performances** : budgets chiffrés (scan, re-scan, focus, mémoire, démarrage) à ajuster après mesures. *(journal 13)*
- [ ] **TODO-7 Médiathèque de démo** : choisir ≥ 10 films, une série, ≥ 50 morceaux, 3 podcasts ; au moins un morceau chanté avec paroles ; vérifier la licence de chaque média. L'idée « musiques de Minecraft » est en suspens : à vérifier : elles ne semblent pas sous licence libre. *(journal 15)*
- [ ] **TODO-8 Décisions techniques ouvertes** : framework serveur Rust (axum / actix-web / warp), outil e2e mobile (Detox / Maestro), client SMB en Rust (libsmbclient ou crate pure Rust). *(ADR-005, 006, 013)*
- [ ] **TODO-9 Bonus à garder en tête** : fournisseur de paroles en extension, share intent Android, widget météo. *(journal 5, 11, 15)*
- [ ] **TODO-10 Organisation** : pas de spécialisation fixe, donc répartir les issues entre les 3 membres ; page Home du wiki non reçue. *(journal 4)*
- [ ] **TODO-11 Fichiers du dépôt** : modèle d'issue (objectif, critères d'acceptation, dépendances), modèle de PR (case « AI used on this PR »), section « AI usage » du README, `LICENSE` GPL-3.0, `CONTRIBUTING.md`. *(journal 14 et Scrumban)*

---

## Résumé rapide des décisions (ADR acceptés)

| ADR | Sujet | Décision |
|-----|-------|----------|
| 001 | Desktop | Rust + Tauri, frontend React. Cibles : Linux + Windows |
| 002 | Lecture média | libmpv |
| 003 | Mobile | React Native + TypeScript. Cible : Android |
| 004 | Persistance locale | SQLite (WAL, FTS5) |
| 005 | Protocole de source réseau | SMB (SMB2/3) |
| 006 | Contrôle à distance | HTTPS + JSON, événements via WebSocket sécurisé. **Ouvert :** framework serveur Rust (axum / actix-web / warp) |
| 007 | mDNS / Zeroconf | Services natifs : Avahi (Linux), DNS-SD (Windows), NsdManager (Android) |
| 008 | Identifiants & crypto | Crate `keyring` + coffre chiffré en fallback ; RustCrypto (`argon2`, `chacha20poly1305`, `rand`) |
| 009 | Extensions | WebAssembly avec Wasmtime |
| 010 | Métadonnées | Regex maison (noms de fichiers), `lofty` (tags), crate `rss` ; TMDB, MusicBrainz, Cover Art Archive |
| 011 | Thèmes | Définitions JSON validées par JSON Schema |
| 012 | Build & dépendances | Cargo + pnpm (Tauri CLI) ; React Native CLI + Gradle / Android SDK ; scripts Bash + PowerShell |
| 013 | Tests & qualité | Rust test + wiremock ; Vitest + RTL ; Jest + RNTL ; Orca / NVDA / TalkBack ; rustfmt, Clippy, ESLint, Prettier, tsc. **Ouvert :** e2e mobile (Detox / Maestro) |
| 014 | CI & livraison | GitHub Actions ; AppImage ; NSIS ; APK Android |

Points ouverts annoncés dans le wiki : framework serveur Rust (ADR-006) et outil de test end-to-end mobile (ADR-013).

---

## Sidebar du wiki

**[[Home]]**

**Conventions**

- [[Branches]]
- [[Commits]]
- [[Pull requests|Pull-requests]]
- [[Scrumban]]

**[[ADR|Technology-ADR-choices]]**

- [[001 Desktop framework|ADR-001-Desktop-framework]]
- [[002 Media playback|ADR-002-Media-playback-engine]]
- [[003 Mobile framework|ADR-003-Mobile-framework]]
- [[004 Local persistence|ADR-004-Local-persistence]]
- [[005 Network protocol|ADR-005-Network-media-source-protocol]]
- [[006 Remote control|ADR-006-Remote-control-transport]]
- [[007 mDNS/Zeroconf|ADR-007-mDNS-Zeroconf]]
- [[008 Credentials & crypto|ADR-008-Credential-storage-and-cryptography]]
- [[009 Extensions|ADR-009-Extension-execution]]
- [[010 Media metadata|ADR-010-Media-recognition-and-metadata]]
- [[011 Themes|ADR-011-Theme-definition]]
- [[012 Build & dependencies|ADR-012-Build-and-dependency-management]]
- [[013 Testing & quality|ADR-013-Testing-and-quality-tools]]
- [[014 CI & delivery|ADR-014-CI-and-package-delivery]]

---

# Conventions

## Branches

* Keep `main` usable and protected.
* Create branches from the latest `main`.
* Use one short-lived branch per focused contribution.
* Name branches `<type>/<issue-number>-<short-description>`.
* Use the commit types: `feat`, `fix`, `docs`, `refactor`, `test`, `ci`, `chore`.
* Merge through a pull request, then delete the branch.

Example: `docs/12-update-installation-guide`.

## Commits

Use `<type>(<scope>): <short description>`. The scope is optional.

| Type | Purpose |
|------|---------|
| `feat` | Add or change a feature |
| `fix` | Fix a bug |
| `docs` | Update documentation |
| `refactor` | Restructure code without changing behavior |
| `test` | Add or improve tests |
| `ci` | Update automation or packaging |
| `chore` | Maintain dependencies or configuration |

* Keep each commit focused on one change.
* Start the description with a verb.
* Avoid vague messages such as `update` or `fix stuff`.

Example: `docs(setup): clarify installation steps`.

## Pull requests

* Link the issue and use a title following the commit convention.
* Explain what changed and how it was checked.
* Keep the change small; use a draft while work is incomplete.
* Require approval from at least one other teammate.
* Address review feedback and pass all required CI checks before merging.
* Use squash merge and preserve co-author credit for shared work.
* Close the issue only when all its acceptance criteria are met.

Protect `main` in GitHub: require pull requests, one approval and CI checks; block direct pushes and force pushes. Apply these rules to the whole team.

---

# Technology ADR choices (index)

Status: All ADRs are accepted. Remaining open points are listed in ADR-006 (server framework) and ADR-013 (mobile end-to-end tool).

Contexts refer to the supplied `EpiKodi_FR(3).pdf` brief. Options are unranked; choices that depend on another ADR remain conditional.

Decisions:

* [ADR-001: Desktop framework and target operating systems](https://github.com/victorboudet/EpiKodi/wiki/ADR-001-Desktop-framework)
* [ADR-002: Media playback engine](https://github.com/victorboudet/EpiKodi/wiki/ADR-002-Media-playback-engine)
* [ADR-003: Mobile framework and target platform](https://github.com/victorboudet/EpiKodi/wiki/ADR-003-Mobile-framework)
* [ADR-004: Local persistence technology](https://github.com/victorboudet/EpiKodi/wiki/ADR-004-Local-persistence)
* [ADR-005: Network media-source protocol](https://github.com/victorboudet/EpiKodi/wiki/ADR-005-Network-media-source-protocol)
* [ADR-006: Remote-control transport and server technology](https://github.com/victorboudet/EpiKodi/wiki/ADR-006-Remote-control-transport)
* [ADR-007: mDNS/Zeroconf implementation](https://github.com/victorboudet/EpiKodi/wiki/ADR-007-mDNS-Zeroconf)
* [ADR-008: Credential storage and cryptography libraries](https://github.com/victorboudet/EpiKodi/wiki/ADR-008-Credential-storage-and-cryptography)
* [ADR-009: Extension execution technology](https://github.com/victorboudet/EpiKodi/wiki/ADR-009-Extension-execution)
* [ADR-010: Media recognition and metadata technologies](https://github.com/victorboudet/EpiKodi/wiki/ADR-010-Media-recognition-and-metadata)
* [ADR-011: Theme-definition technology](https://github.com/victorboudet/EpiKodi/wiki/ADR-011-Theme-definition)
* [ADR-012: Build and dependency-management tools](https://github.com/victorboudet/EpiKodi/wiki/ADR-012-Build-and-dependency-management)
* [ADR-013: Testing and quality tools](https://github.com/victorboudet/EpiKodi/wiki/ADR-013-Testing-and-quality-tools)
* [ADR-014: CI and package-delivery technologies](https://github.com/victorboudet/EpiKodi/wiki/ADR-014-CI-and-package-delivery)

---

# ADR-001: Desktop framework and target operating systems

**Status:** Accepted

### Context

The application must support Linux and either Windows or macOS, a fullscreen television interface, keyboard navigation, accessibility, and native media playback (§02-B, p. 3; §03-A, p. 7).

### Technology choices

* A. C++ with Qt Quick/QML: native-library integration and declarative UI; requires C++ ownership, threading, and QML skills.
* B. TypeScript with Electron: web-based UI development; requires native playback integration alongside the Chromium runtime.
* C. Rust with Tauri and a web frontend: combines a Rust backend with web UI technologies; requires bridging the UI and native playback engine.

Desktop target choices: Linux + Windows, or Linux + macOS.

### Decision

**C. Rust with Tauri, with a React frontend.**

* Team skills: the team already knows TypeScript and React, and the same stack is reused on mobile (ADR-003).
* Rust core: memory safety for the native parts (libmpv, Wasmtime in ADR-009, network and crypto).
* Lighter than Electron: Tauri uses the system webview instead of bundling Chromium, so the app is smaller.

**Desktop targets: Linux + Windows.**

* No Apple hardware or macOS runners needed.
* Tauri builds Windows installers and supports WebDriver testing on both Linux and Windows.
* NVDA is free for accessibility checks.
* Trade-off: two web engines to test (WebKitGTK and WebView2), and libmpv DLLs must be bundled on Windows.
* Linux + macOS was rejected: it needs Mac hardware or macOS runners, and Tauri's WebDriver testing does not support macOS.

---

# ADR-002: Media playback engine

**Status:** Accepted

### Context

Playback must use a native library, support common audio/video formats, track selection, subtitles, seeking, and playback-state reporting. Browser-integrated playback is prohibited (§02-B/D, pp. 3-4).

### Technology choices

* A. libmpv: command, event, and rendering APIs; embedding and graphics integration must match the desktop framework.
* B. libVLC: an embeddable audio/video engine; native video-surface integration and runtime packaging need validation.
* C. GStreamer: configurable media pipelines; requires pipeline construction and management of the necessary plugins.

### Decision

**A. libmpv.**

* Its command and event APIs cover what the brief asks for: track selection, subtitles, seeking and playback-state reporting.
* It plays HTTP(S) URLs directly and accepts custom stream callbacks, which helps for network sources (ADR-005).

---

# ADR-003: Mobile framework and target platform

**Status:** Accepted

### Context

One mobile platform is required, with discovery, pairing, remote controls, media sharing, and accessibility. PWA, Ionic/Capacitor, Cordova, and simple WebView wrappers are prohibited (§02-F, pp. 5-6).

### Technology choices

* A. Kotlin with Jetpack Compose: native Android development and direct access to Android APIs; targets Android.
* B. Swift with SwiftUI: native iOS development and direct access to Apple APIs; requires a macOS development/build environment.
* C. Flutter with Dart: a cross-platform UI framework; platform integrations and accessibility must be validated on the chosen target.
* D. React Native with TypeScript: a cross-platform mobile framework; native modules may be needed for platform-specific features.

Mobile target choices: Android or iOS. For Flutter and React Native, only one target is required by the brief.

### Decision

**D. React Native with TypeScript.**

* The team already knows TypeScript and React, which are also used by the desktop frontend (ADR-001).
* Native modules are still possible where needed (mDNS, keychain, certificate pinning).

**Mobile target: Android.**

* Can be developed and built on Linux or Windows, no Mac needed.
* The APK (ADR-014) installs directly on any device, without signing constraints.
* NsdManager provides mDNS discovery; TalkBack and Accessibility Scanner are free.
* Trade-off: a wide range of devices and Android versions to test.
* iOS was rejected: builds need macOS and Xcode, and installing on a real device needs Apple signing.

---

# ADR-004: Local persistence technology

**Status:** Accepted

### Context

The media center must retain metadata, profiles, progress, favorites, playlists, and scan state, and remain browsable offline (§02-C/D, pp. 3-4).

### Technology choices

* A. SQLite: embedded relational database without a separate service; write concurrency and migrations require management.
  * Pros: a single file next to the application, nothing to install; SQL queries and indexes for browsing, filtering and sorting large libraries; full-text search with FTS5; mature Rust crates (`rusqlite`, `sqlx`).
  * Cons: one writer at a time (WAL mode lets reads continue during writes); schema migrations must be versioned by the project.
* B. PostgreSQL running locally: a database server with concurrent access capabilities; adds installation, configuration, and service maintenance.
  * Pros: strong concurrent writes and advanced SQL.
  * Cons: every user must install and run a database service, or the installer must bundle and manage one; works against the 15-minute setup target (ADR-012) and simple installable packages (ADR-014); more than a single-user local application needs.
* C. Structured JSON files: directly readable and easy to inspect; relational queries, atomic updates, and concurrent writes require more application code.
  * Pros: no dependency beyond `serde_json`; easy to inspect and debug.
  * Cons: files are loaded into memory and rewritten as a whole; atomic writes (temporary file then rename) and serialization of concurrent writers (scanner, UI, remote API) are project code; no indexes for large libraries.

### Decision

**A. SQLite.**

* A single file next to the app, nothing for the user to install (keeps ADR-012 and ADR-014 simple).
* SQL and indexes for browsing, filtering and sorting large libraries, plus FTS5 for search.
* Single-writer limit is acceptable for a single-user local app (WAL mode keeps reads working).

---


# ADR-005: Network media-source protocol

**Status:** Accepted

### Context

At least one standard network protocol must support sources added from the interface, credentials when needed, and graceful handling of unavailable shares (§02-C, pp. 3-4).

### Technology choices

At least one protocol is required. For any protocol libmpv cannot open directly, the core can feed data to the player through libmpv's custom stream callbacks.

* A. SMB: commonly supported by NAS devices and Windows shares; client-library integration and authentication need cross-platform validation.
  * Pros: what most users already have (NAS, Windows shared folders, Samba); username/password authentication matches the brief's credential requirement.
  * Cons: Rust options are bindings to Samba's `libsmbclient` (an extra native dependency per platform) or younger pure-Rust crates whose maturity must be checked; must support SMB2/3, as SMB1 is disabled almost everywhere.
* B. WebDAV over HTTPS: directory listing and file access over HTTP; requires compatible servers and correct handling of seeking, authentication, and certificates.
  * Pros: built on HTTP: listing is a `PROPFIND` request and reading uses `GET` with `Range` headers, so `reqwest` and an XML parser are enough; libmpv plays HTTPS URLs directly, with credentials passed as headers.
  * Cons: fewer users have a WebDAV share (Nextcloud, some NAS, Apache/nginx); seeking needs servers that support range requests; self-signed certificates on home servers must be handled.
* C. NFS: network filesystem access; integration and setup depend on the chosen desktop systems.
  * Pros: common on Linux-based NAS; efficient for large files.
  * Cons: usually mounted by the operating system with administrator rights, which is hard to drive from the interface; a user-space client (`libnfs`) avoids mounting but adds a native dependency; access control is based on host and user IDs rather than username/password; the Windows NFS client is only available on some editions.
* D. DLNA/UPnP: media-server discovery and browsing; available metadata and playback behavior depend on server capabilities.
  * Pros: servers are discovered automatically (SSDP); media is served over HTTP, which libmpv plays directly; works with MiniDLNA, Jellyfin, Plex and many NAS.
  * Cons: usually no authentication, so the brief's credential handling is barely exercised; folder structure and metadata depend on each server; Rust UPnP crates are less common, though SSDP and SOAP can be built on HTTP and XML libraries.

### Decision

**A. SMB (SMB2/3).**

* What most users already have: NAS, Windows shared folders, Samba.
* Username/password authentication matches the brief's credential requirement (stored as in ADR-008).

---

# ADR-006: Remote-control transport and server technology

**Status:** Accepted

### Context

The media center must expose an HTTP/WebSocket control API on the local network, provide current playback state, and authenticate paired devices (§02-F, p. 5; §03-B, p. 8).

### Technology choices

Transport options:

* A. HTTPS with JSON commands and secure WebSocket events: separates request/response operations from pushed state; requires handling both communication paths.
  * Pros: commands are plain HTTP requests, easy to document and test with standard tools (curl, HTTP mocks); playback state is pushed instantly.
  * Cons: authentication and reconnection must be handled on both channels.
* B. Secure WebSockets with JSON commands and events: uses one bidirectional channel; requires application-level request identifiers, replies, and reconnect handling.
  * Pros: one connection and the lowest latency; a single place for authentication.
  * Cons: the project defines its own request/reply protocol (identifiers, errors, timeouts); harder to test and debug with standard HTTP tools.
* C. HTTPS with JSON and polling: uses request/response communication throughout; update frequency trades responsiveness against repeated requests.
  * Pros: the simplest to implement and test.
  * Cons: the remote shows state with a delay (seek position, track changes); frequent polling costs battery and traffic on the phone.

For every option: HTTPS on a local network means self-signed certificates. React Native rejects them by default, so pairing should exchange and pin the certificate fingerprint, which needs a native module (ADR-003).

Server implementation: ADR-001 chose Rust, so the server is a Rust HTTP/WebSocket framework. The Qt, C++ and Node.js options no longer apply.

* axum: built on `tokio` and `hyper`, with WebSocket support included; widely used and modular.
* actix-web: mature and fast; WebSockets through `actix-ws`; its own actor-based runtime model.
* warp: composable filter-based API; less actively developed than the two above.

### Decision

**A. HTTPS with JSON commands and secure WebSocket events.**

* Commands are plain HTTP requests: easy to document and test with standard tools.
* Playback state is pushed instantly over the WebSocket, so the remote stays in sync without polling.
* Trade-off: authentication and reconnection are handled on both channels.

**Open point:** the Rust server framework (axum, actix-web or warp) is not decided yet.

---

# ADR-007: mDNS/Zeroconf implementation

**Status:** Accepted

### Context

Automatic local discovery through mDNS/Zeroconf is required. The implementation remains open; manual address entry alone cannot replace discovery (§02-F, p. 5).

### Technology choices

The desktop application advertises a service (for example `_epikodi._tcp`) and the mobile app browses for it. Because ADR-003 chose React Native, the mobile side always uses the platform's native API (NsdManager on Android, Bonjour on iOS) through a community package or a project-owned native module. The real choice is on the desktop side.

* A. Platform-native services: Avahi on Linux, Windows DNS Service Discovery APIs on Windows, Bonjour on macOS/iOS, and Android NsdManager on Android. Requires platform adapters for the selected targets.
  * Pros: cooperates with the system's own responder, so there is no conflict on UDP port 5353; the most reliable behavior on each OS.
  * Cons: one Rust adapter per desktop OS (Avahi over D-Bus, Windows APIs, or Bonjour); Avahi must be installed and running on Linux.
* B. A cross-platform mDNS/DNS-SD library: shares discovery code across desktop targets; supported platforms, maintenance, and behavior alongside system discovery services need evaluation.
  * Pros: one desktop implementation in Rust (for example the pure-Rust `mdns-sd` crate), no system dependency.
  * Cons: runs its own responder next to the system's (Avahi, Bonjour), which must be tested; the Windows firewall may block it.
  * Note: does not cover mobile, so with React Native this effectively becomes option C.
* C. A hybrid implementation: a cross-platform desktop library with native discovery APIs on mobile; combines a shared desktop implementation with platform-specific mobile integration.
  * Pros: one Rust implementation on desktop and the most reliable API on mobile.
  * Cons: same desktop caveats as option B.

### Decision

**A. Platform-native services.**

* The most reliable behavior on each OS, since it uses the responder the system already runs.
* Only two desktop adapters are needed with the chosen targets (ADR-001): Avahi on Linux and the Windows DNS-SD APIs.
* Mobile uses Android NsdManager (ADR-003).

---

# ADR-008: Credential storage and cryptography libraries

**Status:** Accepted

### Context

Share credentials must never be stored in plaintext. Pairing credentials and parental-control codes also require protection (§02-B/C, p. 3; §03-B, p. 8).

### Technology choices

Credential-storage options:

* A. Cross-platform OS-keychain abstraction: for example, QtKeychain if Qt is chosen; reduces platform-specific code but depends on available OS backends.
  * With the chosen stack: QtKeychain does not apply; the Rust equivalent is the `keyring` crate (Secret Service on Linux, Windows Credential Manager, macOS Keychain).
  * Pros: one API for all desktop targets; secrets are protected by the user's OS session.
  * Cons: on Linux it needs a running Secret Service (GNOME Keyring, KWallet), which minimal or kiosk-style setups may lack, so a fallback is needed.
* B. Direct platform APIs: Linux Secret Service/KWallet, Windows Credential Store, Apple Keychain, and Android Keystore-backed encryption; requires separate platform implementations.
  * Pros: full control over each platform's features.
  * Cons: several implementations to write and test, for the same result as option A.
* C. An encrypted application vault unlocked by a user-supplied secret: provides application-managed storage; adds unlocking, recovery, and key-management work.
  * Pros: works the same everywhere, without OS services; Tauri's Stronghold plugin is an existing implementation.
  * Cons: the user must type a master password, which is awkward on a TV with a remote; a forgotten password loses every stored credential.

On mobile: whatever the desktop choice, the React Native app stores its pairing token in the iOS Keychain or Android Keystore through a native module (for example `react-native-keychain`).

Cryptography-library options:

* libsodium: a dedicated library for operations such as password hashing and secure random generation.
  * Pros: Argon2id for hashing parental-control codes and pairing secrets, secure random generation, authenticated encryption, with an API that is hard to misuse.
  * Cons: a native dependency to build and ship for each target; Rust bindings are thinner than the pure-Rust alternative below.
* Platform cryptographic APIs: use each operating system's facilities; available algorithms and bindings must be checked across the chosen targets.
  * Pros: no additional dependency on Windows and Apple platforms.
  * Cons: Linux has no single platform crypto API; memory-hard password hashing such as Argon2 is usually missing; different code per platform.
* Pure-Rust alternative: the RustCrypto crates (`argon2`, `chacha20poly1305`, etc.) together with `rand` cover the same needs without any native dependency.

### Decision

**Credential storage: A. `keyring` crate, with C. an encrypted vault as fallback.**

* One API for Linux (Secret Service) and Windows (Credential Manager); secrets are protected by the user's OS session.
* If no Secret Service is running on Linux, the app falls back to an encrypted vault unlocked by a master password, so credentials are never stored in plaintext.
* On mobile, the pairing token goes in the Android Keystore through a native module.

**Cryptography: pure-Rust RustCrypto crates (`argon2`, `chacha20poly1305`, …) with `rand`.**

* Covers the same needs as libsodium (Argon2id hashing, encryption, secure random) without a native dependency to build and ship.

---

# ADR-009: Extension execution technology

**Status:** Accepted

### Context

The team must create its own extension format, API, loading, permissions, and lifecycle. Extensions must be isolated and resource-limited; existing browser/framework extension systems do not satisfy the brief (§02-E, pp. 4-5).

### Technology choices

* A. WebAssembly with Wasmtime: guest-memory isolation, explicit host imports, and execution controls; requires a Wasm-compatible extension toolchain and a project-owned host API.
* B. Lua in isolated worker processes: scripting-based authoring; exposed libraries, host permissions, CPU use, and memory use need explicit restrictions.
* C. JavaScript in isolated worker processes: scripting-based authoring; the runtime must expose only permitted capabilities and enforce resource limits.
* D. Native extensions in OS-sandboxed worker processes: allows native code; requires substantial platform-specific sandboxing and resource controls. A separate process alone is insufficient.

### Decision

**A. WebAssembly with Wasmtime.**

* Extensions run in isolated guest memory and can only call the host functions we expose, which gives us a permission system.
* Wasmtime can limit execution and memory, which covers the resource-limit requirement.
* Wasmtime is a Rust library, so it fits directly in the Rust core (ADR-001).

---

# ADR-010: Media recognition and metadata technologies

**Status:** Accepted

### Context

The library must recognize filenames, read audio tags, retrieve metadata and artwork, support podcast RSS feeds, and retain cached results offline (§02-C/D, p. 4).

### Technology choices

**Filename-recognition options:**

* A. Project-owned parsing rules using the selected language's regex tools: directly adjustable; requires maintaining ambiguous-name and episode-format cases.
  * With the chosen stack: the Rust `regex` crate, covering patterns such as `S01E02`, `1x02` and `(2019)`.
  * Pros: no dependency; behavior fully understood and testable with a corpus of sample filenames.
  * Cons: edge cases (anime numbering, multi-episode files, release tags) have to be found and maintained by the team.
* B. A dedicated filename-recognition library: reuses existing parsing behavior; language compatibility and recognition coverage need evaluation.
  * Pros: benefits from rules built and tested on large numbers of real filenames.
  * Cons: the reference library, guessit, is written in Python; Rust alternatives are fewer and their coverage must be checked.

**Audio-tag options:**

* A. TagLib: a dedicated tag-reading library with native integration requirements.
  * Pros: reads ID3, Vorbis comments, MP4 and other tag formats reliably.
  * Cons: a C++ library, used from Rust through its C API; another native dependency to package.
  * Pure-Rust alternative: the `lofty` crate reads the same tag formats without a native dependency.
* B. Metadata facilities exposed by the selected media engine: reuses an existing dependency; supported fields and scan behavior need validation.
  * With the chosen stack: libmpv's metadata property (ADR-002).
  * Pros: no new dependency.
  * Cons: libmpv only exposes metadata once a file is loaded, which is slow when scanning thousands of files; fields such as embedded artwork are harder to get.

**Metadata services to consider by media type:**

* TMDB: movie and television metadata and artwork. Requires a free API key and attribution, and has rate limits.
* MusicBrainz: artist, album, and recording metadata. No key, but limited to about one request per second and requires an identifying User-Agent.
* Cover Art Archive: music artwork associated with MusicBrainz identifiers. No key.
* Publisher RSS feeds: podcast and episode information. Fetched directly from each feed's URL.

For every service, results and artwork are cached locally (ADR-004) for offline browsing, and tests use recorded responses instead of live calls (ADR-013).

**RSS parsing options:** a general XML parser with project-owned RSS handling, or a dedicated feed-parsing library compatible with the selected stack.

* General XML parser (for example `quick-xml`): full control, but RSS variants and the iTunes podcast namespace must be handled by the project.
* Dedicated feed library (for example `rss` or `feed-rs`): handles RSS variants (and Atom for `feed-rs`) out of the box; check support for the iTunes podcast fields.

### Decision

| Need | Choice | Why |
|------|--------|-----|
| Filename recognition | A. Own rules with the `regex` crate | No dependency; behavior fully understood and tested with a corpus of sample filenames |
| Audio tags | `lofty` (pure Rust) | Reads the same formats as TagLib without a native dependency, and much faster than loading each file in libmpv |
| Podcast RSS | `rss` crate | Handles RSS variants out of the box, including the iTunes podcast fields |

---

# ADR-011: Theme-definition technology

**Status:** Accepted

### Context

Two complete themes must change colors, typography, and home-screen layout without restarting (§02-E, p. 5).

### Technology choices

Whatever the format, the React frontend (ADR-001) applies a theme by setting CSS variables and choosing layout components, which makes switching without a restart straightforward.

* A. JSON theme definitions: structured data consumed by application-owned components; needs a schema, validation, and a supported layout vocabulary.
  * Pros: read natively by the React frontend and by Rust (`serde_json`); validated with a JSON Schema; themes cannot run code.
  * Cons: no comments, less pleasant to edit by hand; layout options are limited to the vocabulary the project defines.
* B. TOML or YAML theme definitions: configuration-oriented text formats; needs a parser, validation, and runtime application of the values.
  * Pros: easier to write by hand, with comments; same safety as JSON.
  * Cons: an extra parser, either in the Rust core (sending the result to the frontend as JSON) or in the frontend; validation must still be written.
* C. Framework-native styling: QML styling for Qt or CSS variables/stylesheets for a web-based desktop UI; ties themes to ADR-001 and requires control over executable theme content.
  * With the chosen stack: CSS stylesheets and variables.
  * Pros: full CSS power (grid layouts, fonts, animations) with no format to design.
  * Cons: a theme can break or hide the interface, including accessibility features; CSS can load external resources. Acceptable if only the team writes themes, risky if users or extensions can install them.

### Decision

**A. JSON theme definitions.**

* Read natively by the React frontend and by Rust (`serde_json`), no extra parser.
* Validated with a JSON Schema.
* Themes are data only: unlike CSS themes, they cannot run code or load external resources.

---

# ADR-012: Build and dependency-management tools

**Status:** Accepted

### Context

Builds must cover the chosen desktop and mobile targets, lock dependencies, and support a contributor setup within the brief's 15-minute target (§03-B, pp. 7-9).

### Technology choices

**Desktop options:** ADR-001 chose Rust with Tauri, so only option C applies. Options A and B (CMake with vcpkg or Conan) and D (Electron tooling) no longer apply.

* C. Cargo with npm or pnpm: Rust builds and web-frontend dependencies for a Tauri-based application.
  * The Tauri CLI drives both (`tauri dev`, `tauri build`); dependencies are locked by `Cargo.lock` and the JavaScript lockfile.
  * libmpv is a native dependency outside Cargo: found through `pkg-config` on Linux, and shipped as prebuilt libraries on Windows or macOS.
  * npm: comes with Node.js, nothing extra to install; slower installs and duplicated packages.
  * pnpm: faster, disk-efficient and stricter about undeclared dependencies; must be installed (for example through Corepack). React Native's Metro bundler needs extra configuration with pnpm's symlinked layout (for example `node-linker=hoisted`) if the mobile app shares the workspace.

**Mobile options:** ADR-003 chose React Native, so the tooling is React Native's with the target's native toolchain.

* React Native CLI: a plain React Native project with its `android/` and `ios/` folders committed; full control over native modules (needed for mDNS, keychain and certificate pinning).
* Expo: managed tooling over React Native; native modules are added through config plugins or by generating the native folders (`expo prebuild`).
* Native toolchain: Gradle and the Android SDK for Android, or Xcode on macOS for iOS, depending on the open point in ADR-003.

**Bootstrap-script options:**

* Python: one script for every OS; preinstalled on most Linux and macOS systems, but not on Windows.
* PowerShell: native on Windows; PowerShell 7 runs on Linux and macOS but must be installed there.
* Separate scripts per OS (for example Bash and PowerShell): each runs with no extra installation, but the logic is duplicated.

### Decision

| Area | Choice | Why |
|------|--------|-----|
| Desktop | Cargo + pnpm, driven by the Tauri CLI | Only option with Tauri; pnpm is faster and stricter about undeclared dependencies |
| Mobile | React Native CLI + Gradle / Android SDK | Full control over the native modules we need (mDNS, keychain, certificate pinning) |
| Bootstrap | Bash + PowerShell scripts | Each runs with nothing extra to install on its OS |

* If the mobile app shares the pnpm workspace, Metro needs `node-linker=hoisted`.

---

# ADR-013: Testing and quality tools

**Status:** Accepted

### Context

The brief requires desktop, extension, API, and mobile tests that run without external API access, plus accessibility checks and performance measurements (§03-A/B, pp. 7-8).

### Technology choices

**Desktop/core test options:** with ADR-001 decided, the core uses option C and the React frontend uses option D. Options A (Qt Test) and B (Catch2 or GoogleTest) no longer apply.

* C. Rust's test framework: Rust unit and integration tests; UI testing requires additional tooling.
  * Covers library scanning, the remote-control API, the extension host and playback logic. HTTP mocks (for example the `wiremock` crate) replace external services.
* D. Vitest or Jest: TypeScript/JavaScript tests; native playback and desktop integration need additional checks.
  * Vitest: native to Vite, which Tauri's frontend templates use; fast, with a Jest-compatible API.
  * Jest: the default in React Native, so one tool for the desktop frontend and the mobile app.
  * Both work with React Testing Library for components.
* End-to-end: Tauri supports WebDriver testing through `tauri-driver` on Linux and Windows, but not on macOS (see the open point in ADR-001).

**Mobile test options:** ADR-003 chose React Native.

* Jest with React Native Testing Library: unit and component tests; included in the default template.
* Detox or Maestro: end-to-end tests on an emulator or simulator. Detox is written in JavaScript and synchronizes with the app; Maestro uses simple YAML flows.

**Accessibility tools by target:** Orca on Linux, NVDA on Windows, VoiceOver on Apple platforms, and TalkBack/Accessibility Scanner on Android.

* Orca always applies; the others depend on the open points in ADR-001 and ADR-003.
* Automated checks with axe-core (for example `jest-axe` or `vitest-axe`) can complement manual screen-reader tests on the React frontend.

**Static-analysis options by stack:** clang-format/clang-tidy, qmllint, rustfmt/Clippy, ESLint/Prettier, or native mobile lint tools.

* With the chosen stack: rustfmt and Clippy for Rust; ESLint, Prettier and the TypeScript compiler (`tsc --noEmit`) for the React frontend and the React Native app; Android Lint or Xcode's analyzer for native module code. clang-format/clang-tidy and qmllint no longer apply.

### Decision

| Area | Choice |
|------|--------|
| Rust core | Rust's built-in test framework, with HTTP mocks (`wiremock`) instead of external services |
| Desktop frontend | Vitest + React Testing Library |
| Mobile app | Jest + React Native Testing Library |
| Accessibility | Orca (Linux), NVDA (Windows), TalkBack / Accessibility Scanner (Android) |
| Static analysis | rustfmt + Clippy, ESLint + Prettier + `tsc --noEmit`, Android Lint |

* Vitest: native to Vite, which Tauri's frontend templates use; fast, with a Jest-compatible API.
* Jest + RNTL: already included in the React Native template.

**Open point:** mobile end-to-end tool (Detox or Maestro) is not decided yet.

---

# ADR-014: CI and package-delivery technologies

**Status:** Accepted

### Context

Pull requests require lint, tests, and builds. Main-branch merges must produce installable desktop and mobile artifacts, and version tags must publish GitHub releases (§03-B, pp. 8-9).

### Technology choices

**CI options:**

* A. GitHub Actions: workflows, artifacts, and releases integrated with GitHub.
  * Pros: the repository is already on GitHub; hosted Linux, Windows and macOS runners; the official `tauri-action` builds the installers and attaches them to a GitHub release on tags.
  * Cons: macOS runners consume minutes faster on private repositories.
* B. GitLab CI/CD connected to the GitHub repository: a separate CI platform requiring repository and release integration.
  * Pros: a full-featured CI platform.
  * Cons: needs repository mirroring and status reporting back to GitHub; releases must still be published to GitHub through its API; macOS runner availability depends on the GitLab plan.
* C. Jenkins: a separately operated CI service requiring runner and infrastructure maintenance.
  * Pros: full control over machines and plugins.
  * Cons: the team hosts and maintains the server and one machine per OS, including a Mac for macOS or iOS builds.

**Linux package options:** AppImage, Flatpak, or a distribution-specific package such as `.deb`.

* AppImage: produced by Tauri's bundler; a single file that runs on most distributions, including its libraries.
* Flatpak: sandboxed and distributable through Flathub, but not produced by Tauri's bundler (needs a separate manifest); the sandbox must be granted network, file and mDNS access.
* `.deb`: produced by Tauri's bundler; native on Debian and Ubuntu with declared dependencies (WebKitGTK, libmpv), but only for that distribution family.

**Windows package options, if Windows is selected:** NSIS installer, MSI, or MSIX.

* NSIS: produced by Tauri's bundler; a classic `-setup.exe`, can be built from Linux.
* MSI: produced by Tauri's bundler (WiX), built on Windows; preferred for managed deployments.
* MSIX: not produced by Tauri's bundler; needs separate tooling and signing.

**macOS package options, if macOS is selected:** an application bundle distributed through a DMG, or a PKG installer.

* DMG: produced by Tauri's bundler with the `.app` inside; the usual drag-to-Applications install.
* PKG: not produced by Tauri's bundler (needs `pkgbuild`); useful only if files must be installed outside the application bundle.
* Either way, without an Apple Developer account the app is unsigned and Gatekeeper warns on first launch.

**Mobile artifact options, determined by ADR-003:** an Android APK or an iOS simulator build. Store publication is not required.

* Android APK: built with Gradle on any CI runner; installable on any device.
* iOS simulator build: built with Xcode on a macOS runner; runs only in the simulator.

### Decision

| Area | Choice | Why |
|------|--------|-----|
| CI | GitHub Actions | The repo is already on GitHub; `tauri-action` builds installers and publishes releases on tags |
| Linux | AppImage | Built by Tauri; a single file that runs on most distributions |
| Windows | NSIS | Built by Tauri; a classic `-setup.exe` that can be built from Linux |
| Mobile | Android APK | Built with Gradle on any runner; installable on any device |

---

## Éléments à retenir pour le backlog (déduits, à confirmer avec le brief PDF et Scrumban)

### Cibles et contraintes

* Cibles : desktop Linux + Windows, mobile Android uniquement.
* Packaging : AppImage (Linux), NSIS `-setup.exe` (Windows), APK (Android). DLL libmpv à embarquer sur Windows ; libmpv via `pkg-config` sur Linux.
* Objectif de mise en route contributeur : 15 minutes (§03-B), avec scripts Bash + PowerShell.
* Tests sans accès aux API externes (mocks `wiremock`, réponses enregistrées).
* Accessibilité : Orca (Linux), NVDA (Windows), TalkBack / Accessibility Scanner (Android), axe-core en complément.
* Releases GitHub publiées sur les tags de version ; artefacts installables produits à chaque merge sur `main`.

### Workflow d'équipe

* Issues numérotées ; branche `<type>/<n°-issue>-<description>` ; commits `type(scope): verbe…`.
* PR avec une approbation et la CI verte ; squash merge ; issue fermée seulement quand tous les critères d'acceptation sont remplis.
* La page Scrumban (colonnes, limites WIP) n'est pas encore reçue : elle fixera les colonnes du GitHub Project.

### Points ouverts (à transformer en spikes / issues de décision)

1. **Framework serveur Rust** : axum, actix-web ou warp (ADR-006).
2. **Outil e2e mobile** : Detox ou Maestro (ADR-013).
3. **Client SMB en Rust** : binding `libsmbclient` (dépendance native par plateforme) ou crate pure Rust plus jeune ; SMB2/3 obligatoire (ADR-005).
4. Fallback coffre chiffré quand aucun Secret Service n'est disponible sous Linux (ADR-008).

### Incohérences mineures relevées dans le wiki (texte laissé tel quel)

* ADR-013 renvoie à « l'open point de ADR-001 » (macOS), alors que ADR-001 est tranché (Linux + Windows).
* ADR-012 et ADR-014 contiennent encore des options macOS/iOS ; ces options ne s'appliquent plus.

### Pistes d'epics pour le GitHub Project (proposition, à valider)

| # | Epic | Contenu principal |
|---|------|-------------------|
| 1 | Socle & outillage | Projet Tauri + React, projet React Native (CLI), Cargo + pnpm, scripts bootstrap Bash/PowerShell, lint/format (rustfmt, Clippy, ESLint, Prettier, tsc) |
| 2 | Lecture média | Intégration libmpv, pistes audio/sous-titres, seek, état de lecture |
| 3 | Bibliothèque & persistance | Schéma SQLite (WAL, FTS5, migrations versionnées), scanner de bibliothèque, favoris, playlists, progression, profils |
| 4 | Sources réseau | SMB2/3, ajout depuis l'interface, gestion des partages indisponibles, stream callbacks libmpv si besoin |
| 5 | Sécurité & identifiants | `keyring` + coffre chiffré en fallback, RustCrypto (Argon2id, chacha20poly1305), code parental |
| 6 | Reconnaissance & métadonnées | Parsing de noms (regex), tags audio (`lofty`), TMDB, MusicBrainz, Cover Art Archive, RSS podcasts (`rss`), cache hors ligne |
| 7 | API de contrôle à distance | HTTPS + JSON + WebSocket sécurisé, état de lecture poussé, appairage et authentification, empreinte de certificat épinglée |
| 8 | Découverte réseau | Annonce `_epikodi._tcp` : Avahi (Linux), DNS-SD (Windows), NsdManager (Android) |
| 9 | Application mobile Android | Découverte, appairage, télécommande, partage de média, accessibilité, modules natifs (mDNS, keychain, pinning) |
| 10 | Extensions | Hôte Wasmtime, API hôte, permissions, cycle de vie, limites CPU/mémoire |
| 11 | Thèmes | Schéma JSON, deux thèmes complets, bascule à chaud (variables CSS + composants de layout) |
| 12 | Interface TV & accessibilité | Plein écran, navigation clavier, lecteurs d'écran, vérifications axe-core |
| 13 | Tests & qualité | Tests Rust + wiremock, Vitest, Jest + RNTL, e2e `tauri-driver`, e2e mobile (après décision), mesures de performance |
| 14 | CI & livraison | GitHub Actions, AppImage, NSIS, APK, `tauri-action`, releases sur tags |
| 15 | Spikes & décisions ouvertes | Framework serveur Rust, Detox vs Maestro, client SMB |

---

## Journal des questions de clarification (réponses de l'équipe)

| # | Sujet | Réponse / statut |
|---|-------|------------------|
| 1 | Nom du produit et nom du dépôt | **Reporté** : le branding sera traité après l'organisation et le backlog. À ne pas oublier : impacte l'identifiant Tauri, l'`applicationId` Android, le type de service mDNS (`_epikodi._tcp` dans l'ADR-007) et les noms de paquets. **TODO :** choisir le nom du produit et trancher le nom du dépôt après l'organisation et le backlog (voir TODO-1). |
| 2 | Tauri + libmpv (compatibilité et faisabilité) | **Décidé :** le spike « fenêtre Tauri qui lit une vidéo via libmpv, interface React par-dessus, sur Linux et Windows » est l'une des toutes premières issues (jalon M1). Pas de demande de confirmation à l'enseignant. Plan B si échec : fenêtre mpv native + interface dans une seconde fenêtre transparente (révision de l'ADR-001). |
| 3 | Documentation : wiki ou `/docs` | **Réponse partielle** : le contenu du wiki sera retravaillé et poussé dans `/docs` **à la fin**. Reste à trancher : langue unique pour toute la doc, et section « Conséquences » dans les ADR. **TODO :** migrer vers `/docs` à la fin, ajouter « Consequences » aux ADR (voir TODO-2). |
| 4 | Organisation et périmètre | **Répartition :** pas de spécialisation fixe, chacun touche un peu à chaque partie (assignation par issue, découpage en tranches verticales plutôt qu'en silos). **Jalons :** la proposition de jalons est acceptée (voir ci-dessous). **Évaluation :** les grilles ne sont pas communiquées aux étudiants, donc on vise tout le périmètre obligatoire du sujet. |
| 5 | « Envoyer vers la télé » | **Décidé :** a) lien vidéo = URL directe uniquement (fichier ou flux lisible par libmpv : MP4, MKV, WebM, HLS), pas de YouTube ; b) musique du téléphone = upload du fichier vers l'API du media center (requête authentifiée), lue depuis un dossier temporaire « reçus » ; c) déclenchement dans l'application via un champ « coller un lien » (et sélecteur de fichier audio pour la musique). Share intent Android : non retenu pour l'instant (plus facultatif). |
| 6 | Profils, reprise de lecture, contrôle parental | **Décidé, modèle « Netflix » :** a) au lancement (et à la demande) un écran « qui regarde ? » sur le media center permet de choisir son profil à la télécommande ou à la souris (la souris reste optionnelle, tout doit rester faisable au clavier) ; un profil peut être verrouillé par un PIN ; le téléphone suit le profil actif. b) la progression est stockée par profil et sert à reprendre un épisode ou un film au bon moment, à proposer l'épisode suivant d'une série, avec une rangée « continuer à regarder » sur l'accueil (enchaînement automatique du suivant, p. 4 du sujet). c) classification validée telle que proposée : certifications TMDB ramenées à quelques niveaux d'âge (tout public, 7+, 12+, 16+, 18+) pour films et séries, indicateur « explicite » pour musique et podcasts, contenu non classé masqué pour un profil enfant (correctible à la main par un adulte), PIN haché avec Argon2id. |
| 7 | Système d'extensions | **Validé tel que proposé.** a) widget d'accueil = description déclarative en JSON renvoyée par l'extension, rendue par les composants React du media center dans le thème actif (accessibilité garantie par l'hôte, pas de rendu graphique libre) ; b) permissions = jeu fixe `network:<domaine>`, `library.read`, `playback.control`, `playback.events`, `storage`, `ui.home-widget`, vues et acceptées à l'installation, tout le reste refusé ; c) arrêt d'une extension : **[À DÉFINIR]** valeurs de départ proposées = 5 s par appel, 64 Mo de mémoire, 10 Mo de stockage, désactivation après 3 échecs consécutifs avec information de l'utilisateur (à ajuster après mesures) ; d) paquet = zip avec `manifest.json` + module `.wasm`, catalogue local = dossier avec `index.json` (nom, version, description, permissions, SHA-256), installation depuis le catalogue ou un fichier. Issue(s) concernée(s) à étiqueter `à définir`. **TODO :** valider les seuils chiffrés après mesures (voir TODO-3). |
| 8 | Thèmes et charte graphique | **[À DÉFINIR]** via des tâches du backlog (thèmes ET mini-charte graphique de 1 à 2 pages, qui dépend aussi du nom du produit, voir point 1). Proposition de départ, non validée et indicative : deux thèmes seulement (le thème par défaut = thème 1) ; thème 1 sombre avec accueil en rangées façon Netflix (continuer à regarder, derniers ajouts, films, séries, musique, podcasts) ; thème 2 clair à contraste élevé avec accueil en grille et menu latéral ; contraste 4,5:1 et focus très visible à 3 m dans les deux, vérifiés par un test automatique sur le JSON du thème. **TODO :** créer les tâches de définition des thèmes et de la charte (voir TODO-4). |
| 9 | Lecteur d'écran et saisie de texte sans souris | **Validé tel que proposé.** a) lecteurs d'écran du système (Orca, NVDA) avec sémantique ARIA soignée dans l'interface React, à vérifier tôt dans une webview plein écran (WebKitGTK + Orca, WebView2 + NVDA) ; synthèse vocale intégrée (crate Rust `tts`) en plan B si l'un des deux ne fonctionne pas. b) clavier virtuel navigable aux flèches (avec pavé numérique dédié au PIN) obligatoire pour la recherche, le PIN et l'ajout d'une source SMB (adresse, identifiant, mot de passe) ; clavier physique accepté s'il est branché ; champ « saisir depuis le téléphone » dans la télécommande, qui envoie le texte à l'API, en amélioration. |
| 10 | Sources SMB : découverte et cas réels | **Validé tel que proposé.** a) ajout manuel obligatoire (adresse, nom du partage, identifiants optionnels) ; détection mDNS `_smb._tcp` seulement au mieux et plus tard (réutilise la couche de découverte de l'ADR-007). b) délais modifiables : 10 s pour se connecter, lecture bloquée plus de 15 s = message « partage lent ou inaccessible » ; quatre états de source (en ligne, hors ligne, identifiants refusés, partage introuvable) ; source hors ligne = bibliothèque consultable via le cache SQLite, éléments grisés, message clair à la lecture, nouvelle tentative toutes les 30 s et bouton « Réessayer » ; fichier déplacé pendant la lecture = arrêt propre avec message, retour à la bibliothèque, scan incrémental le marque comme manquant ; identifiants refusés = on les redemande avec le clavier virtuel. Démonstration : serveur Samba sous Docker. |
| 11 | Paroles de chansons | **Validé.** Sources locales uniquement : champ paroles des tags audio (ID3 `USLT`, commentaire Vorbis, lu par `lofty`) et fichier `.lrc` voisin du morceau, qui permet des paroles synchronisées (ligne en cours mise en évidence). Pas d'API externe de paroles (droit d'auteur, conditions d'usage). Démo : quelques morceaux sous licence libre avec paroles en tags ou en `.lrc`. **Bonus intéressant (non prioritaire, ajoute beaucoup de complexité) :** un fournisseur de paroles sous forme d'extension. |
| 12 | Test « nouvel arrivant » : 15 minutes (p. 7) | **À VOIR EN ÉQUIPE.** Précision : le « nouvel arrivant » est un **développeur extérieur (contributeur)** qui clone le dépôt, pas un utilisateur final ; le parcours d'installation par paquet (AppImage, installeur) relève de la doc utilisateur. Propositions à discuter : a) les 15 minutes couvrent le media center + médiathèque de démo + tests, le mobile est seulement documenté ; b) un script de bootstrap par système (Bash et PowerShell) pour Ubuntu LTS et Windows 11, pas de devcontainer ; c) risque principal = compilation à froid de Rust et Tauri (5 à 10 min), donc job CI qui mesure le temps de bout en bout sur un runner vierge dès M1, dépendances légères, profil de compilation partagé entre l'application et les tests, temps attendu et machine de référence indiqués dans le README ; d) aucune clé TMDB nécessaire grâce à un cache de métadonnées pré-rempli (`TMDB_API_KEY` dans `.env.example` seulement pour enrichir de nouveaux médias), script de démo qui télécharge des films en 480p/720p en parallèle avec empreintes et fichier des licences. **TODO :** en discuter en équipe (voir TODO-5). |
| 13 | Mesures de performance (p. 8) | **Validé tel que proposé, chiffres marqués [À DÉFINIR] (à ajuster après mesures).** a) le « temps de scan » = indexation locale seule (parcours, tags, reconnaissance des noms, écriture SQLite) ; l'enrichissement réseau est mesuré à part et tourne en arrière-plan (MusicBrainz ≈ 1 requête/s, soit ≈ 17 min pour 1 000 morceaux). b) script qui génère une médiathèque synthétique de 1 000 fichiers (noms et tags valides, contenu minimal), reproductible, plus un re-scan incrémental avec une dizaine de fichiers modifiés. c) budgets de départ **[À DÉFINIR]** : scan local de 1 000 fichiers < 30 s ; re-scan incrémental sans changement < 3 s ; réponse au déplacement du focus < 100 ms ; défilement fluide d'une rangée de 1 000 éléments (listes virtualisées) ; mémoire < 300 Mo à l'accueil et < 500 Mo en lecture avec navigation ; démarrage jusqu'à l'accueil < 5 s. d) benchmarks Rust pour le scan + script qui sort un tableau de résultats, exécutés en CI sans bloquer les merges ; le tableau alimente la doc « Exploitation » (p. 10). **TODO :** valider les budgets après mesures (voir TODO-6). |
| 14 | Licence, IA, langue, tests | **Validé tel que proposé, avec un renommage :** la section du README s'appelle **« AI usage »** (et non « Usage de l'IA ») puisque tout est en anglais. a) licence **GPL-3.0** (compatible avec libmpv GPL par défaut, Wasmtime Apache-2.0, Tauri, React) ; b) section « AI usage » dans le README (outils utilisés et usages : code, tests, documentation, visuels) + case « AI used on this PR » dans le modèle de PR ; chaque membre doit pouvoir expliquer n'importe quelle partie du code en soutenance ; c) **anglais partout** : code, commits, issues, documentation, README ; textes de l'interface externalisés (i18n) dès le départ, livrés en anglais, français en option si le temps le permet ; d) `pnpm test` à la racine enchaîne `cargo test`, Vitest et Jest, hors connexion grâce aux mocks, chaque composant gardant aussi sa commande propre ; e) à la migration du wiki vers `/docs`, ajout d'une section « Consequences » à chaque ADR (exigé p. 10). |
| 15 | Extensions livrées et médiathèque de démo | **a) Validé :** trois extensions livrées = (1) source de contenus : catalogue de films du domaine public via l'Internet Archive (`network:archive.org`, tests sur réponses enregistrées) ; (2) fournisseur d'informations : TVmaze pour les séries (`network:api.tvmaze.com`, sans clé, attribution à afficher) ; (3) widget/service : minuteur de mise en veille (`playback.control` + `ui.home-widget`, sans réseau), météo Open-Meteo en bonus. **b) Laissé [À DÉFINIR] (décision de l'équipe) :** le choix précis des titres de la médiathèque de démo est une tâche du backlog. Besoin confirmé : au moins un morceau avec paroles (tags ou `.lrc`) pour la démo. Idée proposée par l'équipe : musiques de Minecraft, **en suspens** : à vérifier : elles semblent protégées par le droit d'auteur (C418, Lena Raine) et pas sous licence libre, ce qui contredit la règle d'or « contenus légaux uniquement » (p. 2) et l'exigence de livrer la licence de chaque média (p. 6). Sources libres à explorer : ccMixter, Jamendo, Free Music Archive (filtrer sur CC BY / CC BY-SA, vérifier morceau par morceau), Kevin MacLeod, Musopen. **TODO :** choisir les médias, vérifier chaque licence (y compris la série et les podcasts candidats), trancher définitivement pour Minecraft (voir TODO-7). |

### Jalons retenus (proposition acceptée)

| Jalon | Échéance | Contenu |
|-------|----------|---------|
| M1 | mi-novembre 2026 | Socle et spikes : libmpv dans Tauri, client SMB, squelette React Native, CI |
| M2 | début décembre 2026 (follow-up facultatif) | Lecture, bibliothèque et télécommande de base démontrables |
| M3 | mi-janvier 2027 | Extensions, thèmes, accessibilité, documentation |
| M4 | fin janvier 2027 | Stabilisation, audit, bibliothèque de démo, soutenance |

Calendrier du sujet : lancement 19 octobre 2026 ; follow-up facultatif en décembre ; soutenance fin janvier 2027 ; rattrapage en février 2027.

---

# Scrumban (page du wiki)

| Status | Meaning | Limit |
|--------|---------|-------|
| Backlog | Work to clarify or prioritize | None |
| Ready | Clear goal, acceptance criteria and known dependencies | 6 |
| In progress | Work has started | 3; one per person |
| In review | Awaiting review or validation | 2 |
| Done | Accepted, checked, documented and integrated where applicable | None |

* Track work as issues in GitHub Projects, with an assignee, labels and status.
* Group issues using milestones or iterations.
* Pull the highest-priority ready item when capacity is available.
* Help review or unblock work before starting more.
* Keep blocked issues in their current status, add `blocked` and explain why. They still count toward the limit.
* Review priorities weekly; demonstrate progress and discuss one improvement every two weeks.
* Post a short progress and blocker update on working days.

### Conséquences pour le backlog (déduites)

* Colonnes du Project : Backlog, Ready, In progress, In review, Done. Limites : Ready 6, In progress 3 (une par personne), In review 2.
* Une issue n'entre en **Ready** que si elle a un objectif clair, des critères d'acceptation et ses dépendances connues : le modèle d'issue doit donc contenir ces trois éléments.
* Chaque issue porte un responsable, au moins un label et un statut, et est rattachée à un milestone (M1 à M4).
* Label `blocked` obligatoire avec explication ; une issue bloquée compte toujours dans la limite.
