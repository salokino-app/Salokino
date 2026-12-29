# Offline downloads

[<-- Overview](overview.md)

A download manager inside Rust saves media on the desktop for offline playback. Source adapters provide access; Rust owns the download, local file and storage limits.

## Flow

1. The user selects Download for an allowed item from a configured source.
2. Rust resolves a downloadable URL or readable stream, creates a job and writes to a temporary file.
3. After successful completion, Rust publishes the local copy and links it to the library item. libmpv can then play it without contacting the source.

Sources may be SMB shares or direct HTTP(S) media. Only sources offering a finite downloadable resource support this action; live-only streams do not.

## Responsibilities

| Part                  | Responsibility                                                                                                                 |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| React                 | Shows Download, progress, Cancel, Retry, Remove and disk usage.                                                                |
| Rust download manager | Queues transfers, checks access, handles failures and enforces the configured download folder and storage limit.               |
| SQLite                | Stores job owner, media/source IDs, status, byte counts, local path and errors; retains library metadata for offline browsing. |
| Source adapter        | Resolves authorized media access; the download manager chooses the local destination.                                          |

## Rules

- Viewers manage their own downloads of allowed media. Admins configure sources, storage limits and the download folder, and can remove any local download ([Architecture > User & Permissions](users-and-permissions.md)).
- Completed copies remain subject to profile restrictions. Removing a download deletes the managed local copy, not the original source or viewing history.
- Failed, cancelled or interrupted transfers are never marked available offline. Rust cleans up abandoned partial files; retry is available after a failure or restart.
- Download bytes stay on disk, outside Tauri events and SQLite. Credentials follow the [Architecture > Interfaces](interfaces.md).

Initial scope is progress, cancellation, retry, removal and completed-file playback. Pause/resume and playback while saving are later improvements, dependent on source capabilities.

## Implementation (#81)

Code is in `apps/desktop/src-tauri/src/downloads`. Downloadable resources are files of an SMB source and podcast enclosures, the only HTTP(S) resources the library has; local files are already offline.

`download_job` (migration 16) holds one row per profile and original, keyed by `(profile_id, source_path)`: the SMB library path or the enclosure address. It has `media_kind`, `media_id`, `source_id`, `title`, `status`, `total_bytes`, `done_bytes`, `local_path`, `error` and timestamps. It references neither the media nor the source, so it outlives both. Status goes `queued`, `downloading`, then `complete`, `failed` or `cancelled`; `removed` keeps the history. Deleting a profile deletes its jobs and copies.

- One transfer runs at a time. It writes `salokino-dl-<job>.<ext>.part`, syncs it and renames it. Only files with that pattern are ever deleted from the folder.
- A copy is complete when the bytes match the size the share or server announced (or the chunked response ended), the share file still has that size, and, at playback, the local file does too. Content is not hashed: neither source gives a checksum.
- HTTP accepts `http` and `https` without embedded logins, follows at most five redirects to such addresses, and refuses HTML answers and responses whose end cannot be told. Thirty silent seconds abandon a transfer.
- The limit (20 GiB until changed) counts every profile's copies. The folder defaults to `downloads` in the app data directory; an admin may choose another existing folder outside every local source. Copies made earlier stay where they are.
- Parental rules are checked when a job is added, again when it starts, and at playback.
- A profile plays its own complete copy in place of the original. Jobs interrupted by closing the app become `failed`; Retry starts them from the beginning.

The Films and Series "Downloaded" filter lists what `download_offline_videos` returns: the active profile's whole copies of titles it may still see.

Not implemented: copying subtitle and lyrics sidecars, and pause/resume.

Related decisions: [ADR-004](../adr/004-local-persistence.md), [ADR-005](../adr/005-network-media-source-protocol.md), [ADR-002](../adr/002-media-playback-engine.md).
