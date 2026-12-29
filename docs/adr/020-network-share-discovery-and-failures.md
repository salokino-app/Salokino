# ADR-020: Network share discovery and failure handling

**Status:** Accepted

## Context

ADR-005 chose SMB. The brief asks that the user can add a source from the interface or pick one among those discovered automatically when the protocol allows it, and that real cases are handled properly: a slow, temporarily unavailable or deleted share, and a file moved during playback. The library stays browsable and the user is clearly informed (§02-C, pp. 3-4).

## Technology choices

Discovery:

* A. Manual addition only.
* B. Manual addition plus best-effort detection of servers advertising `_smb._tcp` over mDNS, reusing the discovery layer of ADR-007.
* C. DLNA/UPnP as a second protocol, which brings automatic discovery for free but doubles the scope.

## Decision

**B, with manual addition as the mandatory path.**

* Manual addition (address, share name, optional credentials) is mandatory; mDNS detection comes later, as a best effort.
* The delays below can be changed after testing:
  * Allow 10 s for connection, authentication and opening the share. A read that reaches its 15 s deadline shows "share slow or unreachable".
  * Four source states: online, offline, credentials refused, share not found (different from server unreachable).
  * Map `STATUS_LOGON_FAILURE` during authentication to credentials refused and `STATUS_BAD_NETWORK_NAME` when opening the share to share not found. Map a transport disconnect to offline. Report failed media reads as stream errors and retry with a fresh SMB session. The [ADR-005 spike](005-network-media-source-protocol.md#spike-evidence) verified the source error categories and deadlines.
* An offline source stays browsable from the SQLite cache; its items are greyed out, playing one shows a clear message, the application retries every 30 s and offers a "Retry" button.
* A file moved during playback stops playback cleanly with a message and returns to the library; the incremental scan marks the file as missing.
* Refused credentials are asked again with the on-screen keyboard (ADR-019).
* For the demonstration, the share is simulated with a Samba server under Docker.

## Consequences

* A source can be offline while its titles stay listed, so playback must report it.
* A folder that looks empty keeps its files in the library, so removing all files needs the source to be removed.
