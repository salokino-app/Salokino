# Offline downloads

[← Overview](overview.md)

**Proposed core feature — teammate review pending.**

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

- Viewers manage their own downloads of allowed media. Admins configure sources, storage limits and the download folder, and can remove any local download ([permissions](users-and-permissions.md)).
- Completed copies remain subject to profile restrictions. Removing a download deletes the managed local copy, not the original source or viewing history.
- Failed, cancelled or interrupted transfers are never marked available offline. Rust cleans up abandoned partial files; retry is available after a failure or restart.
- Download bytes stay on disk, outside Tauri events and SQLite. Credentials follow the [shared interface rules](interfaces.md).

Initial scope is progress, cancellation, retry, removal and completed-file playback. Pause/resume and playback while saving are later improvements, dependent on source capabilities. Job schema, source interface and completion checks remain to be defined.

Related decisions: [SQLite](../adr/004-local-persistence.md), [SMB sources](../adr/005-network-media-source-protocol.md), [native playback](../adr/002-media-playback-engine.md).
