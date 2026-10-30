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

**Open point:** the Rust server framework (axum, actix-web or warp) is not decided yet.
