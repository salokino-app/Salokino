# Main flows

[<-- Overview](overview.md)

These diagrams show only the main steps; details are in [How it works](implementation.md). Return values and errors use the [Architecture > Interfaces](interfaces.md).

## Play a file

```mermaid
flowchart LR
    UI[React] -->|Play media ID| CORE[Rust core]
    CORE -->|Load file| MPV[libmpv]
```

Rust checks profile access, resolves the local/SMB source and restores saved progress. libmpv reports state to Rust, which saves progress and updates clients. Unavailable media produces a clear error ([ADR-002](../adr/002-media-playback-engine.md), [ADR-017](../adr/017-profiles-resume-and-parental-control.md), [ADR-020](../adr/020-network-share-discovery-and-failures.md)).

## Scan a source

```mermaid
flowchart LR
    SOURCE[Local / SMB source] --> SCAN[Scanner]
    SCAN -->|Index| DB[(SQLite)]
    SCAN -->|Background work| META[Metadata services]
    META -->|Enrich| DB
```

React requests a scan through Rust. Local indexing finishes independently of online enrichment; unavailable sources or providers keep their cached data ([ADR-010](../adr/010-media-recognition-and-metadata.md), [ADR-020](../adr/020-network-share-discovery-and-failures.md), [ADR-022](../adr/022-performance-measurement.md)).

## Pair a phone

```mermaid
flowchart LR
    A[Discover via mDNS] --> B[Verify TV pairing data]
    B --> C[Pair over pinned HTTPS]
    C --> D[Store device token]
```

The phone prompts the user to scan the TV’s QR code, verifies the certificate against the scanned fingerprint, and sends the QR secret over pinned HTTPS. If scanning is unavailable, the user confirms that the full fingerprints on both screens match before entering the on-screen code. The phone saves the issued token in Android Keystore-backed storage. Admin actions require separate authentication. [Pairing sequence and recovery](api-pairing.md)

## Send a command

```mermaid
flowchart LR
    PHONE[Phone] -->|HTTPS command| API[Remote API]
    API -->|Authenticate and dispatch| CORE[Rust core]
    CORE -->|Playback action| MPV[libmpv]
```

The API returns the result; WSS pushes state changes to the phone. Navigation commands go to React. The phone follows the TV's active profile ([ADR-006](../adr/006-remote-control-transport.md), [ADR-017](../adr/017-profiles-resume-and-parental-control.md)).

## Install an extension

```mermaid
flowchart LR
    A[Admin chooses ZIP] --> B[Validate package]
    B --> C[Accept permissions]
    C --> D[Run in Wasmtime]
```

Rust verifies [Architecture > Admin & Permissions](users-and-permissions.md), then inspects the manifest, module and catalogue checksum when available. Only the validated package with approved permissions runs; rejection leaves it inactive. The host enforces permissions and resource limits, and supports updates, disabling and removal without restarting ([ADR-009](../adr/009-extension-execution.md), [ADR-018](../adr/018-extension-system-design.md)).
