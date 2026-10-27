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
