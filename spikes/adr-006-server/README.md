# ADR-006 server probe workspace

Reference branch only. Do not merge this directory into `main`; it exists so the
framework comparison in [ADR-006](../../docs/adr/006-remote-control-transport.md)
can be reproduced.

The workspace builds three small HTTPS/WSS servers behind the same contract:

- `axum-probe`: axum 0.8 with `axum-server` and rustls.
- `actix-probe`: actix-web 4 with `actix-ws`.
- `warp-probe`: warp 0.4 with tokio-rustls and hyper-util.
- `probe-support`: shared rcgen certificate, pinned rustls client, HTTPS and WSS helpers.

Each probe binds `127.0.0.1:0`, generates a self-signed certificate in memory and
uses the fixed token `spike-token`. No real credentials or pairing secrets are
involved.

## Checks

```sh
cargo test --workspace --locked
cargo build --release --workspace --locked
```

The Windows cross-build needs `cargo-xwin` and the MSVC target:

```sh
cargo xwin build --release --workspace --target x86_64-pc-windows-msvc
```

Run a probe with `cargo run -p axum-probe` (or `actix-probe`, `warp-probe`). The
binary prints the port; it serves `POST /api/v1/navigation` and
`GET /api/v1/events` over HTTPS/WSS. Ctrl+C shuts it down.

The workspace was tested on 6 December 2026 with Rust 1.100.0 on Ubuntu 24.04
WSL2, and the cross-built `axum-probe.exe` was run on Windows on 8 December 2026
for the HTTPS 204/401 checks. See ADR-006 for the full results and limitations.
