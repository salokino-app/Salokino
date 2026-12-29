# ADR-006: Remote-control transport and server technology

**Status:** Accepted

## Context

The media center must expose an HTTP/WebSocket control API on the local network, provide current playback state, and authenticate paired devices (§02-F, p. 5; §03-B, p. 8).

## Technology choices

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

## Decision

**A. HTTPS with JSON commands and secure WebSocket events.**

* Commands are plain HTTP requests: easy to document and test with standard tools.
* Playback state is pushed instantly over the WebSocket, so the remote stays in sync without polling.
* Trade-off: authentication and reconnection are handled on both channels.

**Server framework: axum 0.8 with axum-server and rustls.**

axum 0.8 runs on the same tokio 1.x and hyper 1.x lines as Tauri and starts through `tauri::async_runtime::spawn` without another runtime. axum-server provides the rustls listener through `tls-rustls-ring`, keeping OpenSSL and aws-lc-rs out of the build. WebSocket upgrades come from axum itself, with authentication before the upgrade. A broadcast sends close code 1001 to active sockets, and `Handle::graceful_shutdown` then stops the listener.

actix-web and warp also passed the probe. axum was preferred because its TLS listener and runtime integration are built in. The probe needed a hand-written TLS accept loop for warp, and actix-web brings its own worker lifecycle.

This decision covers the framework only. The pairing flow (#14), the API catalogue (#15) and decision A remain unchanged.

## Consequences

* Every request needs the pinned certificate and a device token; a changed TV identity means pairing again.
* Clients must refetch the state after a reconnection.
* The TV listens on port 8443, which a firewall may block.

## Server framework comparison

All three candidates passed the probe.

| Criterion      | axum                                                                                     | actix-web                                                                                          | warp                                                                             |
| -------------- | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| TLS            | axum-server with rustls and ring, no OpenSSL                                             | rustls-0_23 with ring, no OpenSSL                                                                  | no built-in TLS, probe uses tokio-rustls and hyper-util around `warp::service`   |
| Authentication | handler check before the upgrade, 401 JSON with `WWW-Authenticate`                       | handler check before `actix_ws::handle`, same response                                             | filter before `warp::ws()`, same response through a rejection                    |
| WebSocket      | `WebSocketUpgrade`, close 1001 and ping/pong tested, close codes 1008 and 1013 available | `actix-ws`, close 1001 and ping/pong tested, close codes 1008 and 1013 available                   | `warp::ws`, close 1001 and ping/pong tested, close codes 1008 and 1013 available |
| Testing        | 5/5 contract tests on loopback, in-process `oneshot` possible                            | 5/5 contract tests on loopback and one multi-thread runtime test, in-process test helpers possible | 5/5 contract tests on loopback, `warp::test` possible                            |
| Shutdown       | broadcast 1001, `graceful_shutdown`, port released                                       | broadcast 1001, `stop(true)`, port released                                                        | broadcast 1001, bounded drain, port released                                     |
| Tauri          | `async_runtime::spawn`, `cargo check` passed                                             | `tokio::spawn` on current-thread and multi-thread runtimes                                         | plain Tokio task, TLS accept loop is app code                                    |
| Result         | Selected                                                                                 | Pass                                                                                               | Pass with TLS glue                                                               |

The probe loaded the certificate and key in memory and set ALPN to `http/1.1`. `ring` 0.17.14 was the only crypto provider. The published `ring` crate uses pregenerated assembly, so NASM is not required. Windows still needs an MSVC-compatible C compiler for the C code. CMake is only required for FIPS builds. `aws-lc-rs` would add NASM on x86-64 Windows unless built with `prebuilt-nasm`. The in-process helpers, close codes 1008/1013 and backpressure were not exercised.

## Candidate maintenance

Versions checked on 6 December 2026.

| Candidate            | Releases                                    | Licence and MSRV             |
| -------------------- | ------------------------------------------- | ---------------------------- |
| axum / axum-server   | 0.8.9 (Apr 2026), 0.9.2 (Nov 2026)          | MIT, MSRV 1.80 and 1.82      |
| actix-web / actix-ws | 4.21.0 (Dec 2026), 0.4.1 (Nov 2026)         | MIT OR Apache-2.0, MSRV 1.89 |
| warp                 | 0.4.4 (Nov 2026), previous 0.4.3 (May 2026) | MIT, MSRV not declared       |

Shared TLS: rustls 0.23.48, tokio-rustls 0.26.6, rcgen 0.14.11. All three repositories had commits in the week before the spike.

## Spike evidence

On 6 December 2026, three probe crates ran on Ubuntu 24.04 WSL2 with Rust 1.100.0; the workspace locked tokio 1.54.1 and hyper 1.12.0, the same versions as Tauri. All three bound `127.0.0.1:0` and generated an rcgen certificate for rustls. An authenticated command returned `204`, while a missing or wrong token returned `401 invalid_token` with `WWW-Authenticate: Bearer`. The WSS endpoint sent one `playback.state` event, and a missing or wrong token received `401` before the upgrade. Shutdown sent close code `1001`, released the port and exited 0.

On 8 December 2026, the cross-built `axum-probe.exe` also ran on Windows. An authenticated request returned `204`, and a request without a token returned `401 invalid_token` with `WWW-Authenticate: Bearer`. That run covered the HTTPS command path only; WSS and shutdown were not exercised on Windows.

| Check          | Result                                                                                                |
| -------------- | ----------------------------------------------------------------------------------------------------- |
| Contract tests | 15/15, plus one actix runtime test                                                                    |
| CLI            | 204, 401 and exit 0 on Ctrl+C                                                                         |
| Builds         | Linux release 30.4 s, Windows MSVC cross-build 28.8 s, Tauri 2.12.5 `cargo check` 47.3 s              |
| Windows run    | cross-built `axum-probe.exe`: 204 with a token, 401 without                                           |
| Isolation      | loopback, ephemeral ports, fixed token, pinned certificate, no DNS/mDNS/metadata/Samba/internet/proxy |

The probe workspace ran `cargo fetch --locked`, `cargo test --workspace --offline`, `cargo build --release --workspace --offline` and `cargo xwin build --release --workspace --target x86_64-pc-windows-msvc`.

## Limitations

- On Windows, only the cross-built axum binary's HTTPS command path was run. WSS, shutdown and the Tauri window were not tested on Windows.
- Only axum was checked inside Tauri. actix-web and warp ran on plain Tokio.
- Load, backpressure, close codes 1008/1013 and the heartbeat timeout were not tested.
- Pairing and certificate provisioning remain #14. warp's TLS accept loop is probe code.
- Only the `ring` provider was built. The frontend was not rebuilt.
