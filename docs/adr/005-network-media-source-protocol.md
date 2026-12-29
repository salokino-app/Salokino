# ADR-005: Network media-source protocol

**Status:** Accepted

## Context

At least one standard network protocol must support sources added from the interface, credentials when needed, and graceful handling of unavailable shares (§02-C, pp. 3-4).

## Technology choices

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

## Decision

**A. SMB (SMB2/3).**

* What most users already have: NAS, Windows shared folders, Samba.
* Username/password authentication matches the brief's credential requirement (stored as in ADR-008).

Use **`smb` 0.12.1** for authenticated scanning and seekable reads on Linux and Windows. It passed the same Samba matrix on both platforms and avoids distributing a separate Samba client library.

Use **libmpv read-only stream callbacks** for authenticated SMB playback with the tested runtimes. Both report `direct_smb=false`. Rust owns the SMB session and hands libmpv an opaque `salokino-smb://` URL. The stream uses a read-only file handle, a byte cursor, positioned reads, the remote file size and explicit close. Credentials are supplied to the SMB client separately from the URL. [libmpv stream API](https://github.com/mpv-player/mpv/blob/master/include/mpv/stream_cb.h)

## Consequences

* The `smb` crate is a 0.x dependency pinned to 0.12.3, after a hang found in 0.12.1.
* Guest shares cannot be added with this client; a user name is required.
* Windows file servers and NAS devices are unverified.

## Client comparison

| Candidate | Maintenance and API | Platform and distribution |
| --- | --- | --- |
| `smb` 0.12.1 | `smb-rs` published 0.11.2 in April 2026 and 0.12.1 in September 2026. The 0.x API can change between releases. `Client::share_connect` accepts credentials separately, `Directory::query` enumerates entries and `File::read_block` reads at an absolute byte offset. | MIT. The upstream project supports Linux and Windows. The locked probe builds with Rust 1.90 on both targets. The Linux binary built without Pavão and the Windows executable have no Samba runtime dependency. Preserve dependency licence notices in release packaging. [smb-rs](https://github.com/afiffon/smb-rs) · [Crate release history](https://crates.io/crates/smb/versions) |
| `pavao` 0.3.1 + `libsmbclient` | Pavão published 0.3.0 and 0.3.1 in September 2026. Samba maintains the native SMB client independently. `SmbCredentials`, `list_dir` (native `readdir`), `open_with`, and standard `Read`/`Seek` passed the Linux comparison. Pavão serializes native calls across clients in the process, so a blocked read can delay another source. | MIT wrapper over Samba's GPL-3.0-or-later client code. An AppImage shipping it would need `libsmbclient.so.0`, its dependent Samba libraries, notices and corresponding source for the distributed GPL components. Pavão's documented targets are Unix systems. A native Windows build and NSIS distribution path remain unverified. [Pavão](https://github.com/veeso/pavao) · [Samba client source](https://github.com/samba-team/samba/blob/samba-4.24.7/source3/libsmb/libsmb_file.c) · [Samba release history](https://www.samba.org/samba/history/) |

## Spike evidence

On 28 November 2026, a standalone Rust 1.90.0 probe tested a read-only share on Samba 4.24.7 with required signing and disposable password authentication. The fixture used `quay.io/samba.org/samba-server@sha256:dd8ea6beceed95f2bced55c8ab4b22157b21937948d3a4dc29cbab7d73a6ee4b`, with container TCP 445 mapped to host port 10445. Each run fixed both `server min protocol` and `server max protocol` to `SMB2_10` or `SMB3_11`.

| Platform and runtime | SMB 2.1 | SMB 3.1.1 | Paused-server deadlines |
| --- | --- | --- | --- |
| Debian 13 x86-64 userland in Docker on WSL2, libmpv 0.40.0 (API 2.5) | Pass | Pass | Connect 10.001–10.003 s, read 15.001 s |
| Native Windows 11 x64 build 26100, pinned libmpv `20261115-git-3d73d07e6c` (API 2.6), MSVC-target EXE built with `cargo-xwin` | Pass | Pass | Connect 10.006–10.008 s, read 15.003–15.014 s |

* Every run listed the root and a nested directory, matched exact bytes from forward and backward offsets, and verified a short tail read and EOF. Wrong credentials and unknown shares produced distinct errors. Stopping Samba with an open handle caused the next read to fail as transport loss. A fresh authenticated scan succeeded after restart.
* On both platforms, libmpv started the synthetic clip and reported `18.000 s` after an explicit seek. The highest SMB read offset before the seek was 65,536 bytes. The seek triggered a new read at 2,806,954 bytes. The remote file closed when libmpv released the stream. Captured probe output and Samba logs contained neither fixture credential.
* Pavão passed listing, byte reads, seeking and EOF on both dialects with Debian's Samba 4.22.11 `libsmbclient`. The Linux comparison linked `libsmbclient.so.0`. The build with only `smb` and libmpv and the Windows probe both ran without a Samba client library.

The test share held a nested byte fixture and a 24-second H.264 MP4 generated from an FFmpeg test pattern. The probe read a 1,048,699-byte file with byte pattern `(offset ^ (offset >> 8) ^ (offset >> 16)) & 255`. It exercised the deadlines by pausing Samba, then tested transport loss by stopping it with a file open and requesting a new byte range before restarting the container.

## Limitations

* Version 0.12.1 flattens some positioned-read failures into text. The probe recognizes the observed connection-closed messages and enforces its own I/O deadlines. Keep the Tokio runtime active during resource cleanup, including after a deadline, and discard failed handles before retrying. See [ADR-020](020-network-share-discovery-and-failures.md) for source states.
* Validation covered signed Samba password sessions and headless playback. NAS and Windows file-server interoperability, guest and domain authentication, required encryption, playback interruption in the UI and installer verification remain follow-up work.

## Implementation (#58)

* The application uses `smb` 0.12.3. In 0.12.1, the version of the spike, a directory listing can wait forever for a wakeup that was lost; 0.12.3 fixes it.
* A connection or listing that fails for no identified reason is retried once: the client occasionally fails to verify the signature of an answer from a healthy server.
* The tests against Samba are ignored by default. Start the fixture of `scripts/demo-library/samba` (it comes with [#49](https://github.com/salokino-app/Salokino/issues/49)) on an empty folder, then run `SALOKINO_SMB_SERVER=127.0.0.1:1445 SALOKINO_SMB_DIR=<that folder> cargo test --lib smb_source -- --ignored`. ffmpeg is needed.
* Guest access is refused when adding a share: smb 0.12.3 rejects the guest sign-in of Samba ("session setup succeeded before SSPI authentication completed"). Domain accounts, Windows file servers, NAS devices and playback in the Windows build are unverified.
