# Extension package

[<-- Overview](overview.md)

## Manifest

Every package includes a `manifest.json`. Use a stable lowercase reverse-domain `id`, a SemVer `version`, and one of four types: `content-source`, `information-provider`, `widget` or `service`.

The `type` field identifies the extension’s role. A `widget` can be installed with an empty `permissions` list. To supply a home-screen tile, it must request `ui.home-widget` and an admin must grant it.

The sleep timer requests two permissions so it can show a home-screen widget and stop playback.

```json
{
  "id": "org.salokino.sleep-timer",
  "name": "Sleep Timer",
  "version": "1.0.0",
  "author": "Salokino",
  "description": "Stops playback when the timer expires.",
  "type": "widget",
  "permissions": ["playback.control", "ui.home-widget"],
  "entry": "timer.wasm"
}
```

<details>
<summary>Manifest JSON Schema (Draft 2020-12)</summary>

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Salokino extension manifest",
  "type": "object",
  "additionalProperties": false,
  "required": ["id", "name", "version", "author", "description", "type", "permissions", "entry"],
  "properties": {
    "id": {
      "type": "string",
      "pattern": "^[a-z][a-z0-9]*(?:-[a-z0-9]+)*(?:\\.[a-z][a-z0-9]*(?:-[a-z0-9]+)*)+$"
    },
    "name": { "$ref": "#/$defs/text" },
    "version": {
      "type": "string",
      "description": "Semantic Versioning 2.0.0, including optional prerelease and build identifiers.",
      "pattern": "^(?:0|[1-9][0-9]*)\\.(?:0|[1-9][0-9]*)\\.(?:0|[1-9][0-9]*)(?:-(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(?:\\.(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*)?(?:\\+[0-9A-Za-z-]+(?:\\.[0-9A-Za-z-]+)*)?$"
    },
    "author": { "$ref": "#/$defs/text" },
    "description": { "$ref": "#/$defs/text" },
    "type": {
      "enum": ["content-source", "information-provider", "widget", "service"]
    },
    "permissions": {
      "type": "array",
      "uniqueItems": true,
      "items": {
        "anyOf": [
          { "enum": ["library.read", "playback.control", "playback.events", "storage", "ui.home-widget"] },
          {
            "type": "string",
            "maxLength": 261,
            "description": "The network: prefix followed by a lowercase DNS hostname. IP literals and numeric IPv4 address forms are forbidden.",
            "pattern": "^network:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)*$",
            "not": {
              "pattern": "^network:(?:(?:[0-9]+|0x[0-9a-f]*)\\.){0,3}(?:[0-9]+|0x[0-9a-f]*)$"
            }
          }
        ]
      }
    },
    "entry": {
      "type": "string",
      "pattern": "^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.wasm$"
    }
  },
  "$defs": {
    "text": { "type": "string", "pattern": "\\S" }
  }
}
```

</details>

## Requested permissions

An admin approves the requested permissions at installation. Declining leaves the extension inactive. If an update adds a permission or network domain, the previous version stays installed until an admin approves the change. See the [permission data model](data-model-users.md#extension_permission).

Rust checks every host call against both the extension’s grants and the acting user’s access, including age restrictions. Background calls receive no admin privileges from the installer. See [users and permissions](users-and-permissions.md) and [ADR-018](../adr/018-extension-system-design.md).

| Manifest permission | What it allows | What it refuses |
| --- | --- | --- |
| `network:<domain>` | Contact the named host, such as `archive.org`. | Contacting another host, including a subdomain or redirect target, without its own grant. |
| `library.read` | Read library entries visible to the acting user, such as a film’s title. | Editing an entry or reading a film hidden from that profile. |
| `playback.control` | Control the current playback session, for example to stop a film when a sleep timer expires. | Controlling another profile’s playback session. Subscribing to playback events requires `playback.events`. |
| `playback.events` | Receive playback notifications, such as a track ending. | Receiving notifications about what another profile is playing. Pausing or stopping playback requires `playback.control`. |
| `storage` | Read and write the extension’s own persistent data within its storage quota. | Reading another extension’s data or opening arbitrary files on the device. |
| `ui.home-widget` | Supply a declarative home-screen tile for the host to render. | Running extension code in the interface. A tile action that controls playback also requires `playback.control`. |

For every network request, including each redirect, the host requires a grant for the exact destination hostname. Before opening a connection, it resolves the hostname and connects only to a globally routable unicast address from that lookup. A granted name that resolves only to private addresses is unreachable, and the same rule blocks a redirect to loopback.

## ZIP layout

Place `manifest.json` and the module named by `entry` at the ZIP root as regular files. The host matches each stored filename exactly, including case, before extracting any files. It rejects missing, duplicate or extra entries, directories, links, absolute paths and names containing either directory separator (`/` or `\`).

The complete ZIP file may be at most 16 MiB (16,777,216 bytes), including headers. The two files together may expand to at most 32 MiB (33,554,432 bytes). The host counts the ZIP bytes as it reads the archive and the actual output bytes as it decompresses both files. It stops and rejects the package as soon as either limit is exceeded.

```text
sleep-timer-1.0.0.zip
├── manifest.json
└── timer.wasm
```

## Local catalogue

Place `index.json` beside the ZIPs. Its `packages` array contains one entry per ZIP. Each entry requires all seven fields shown below. The host uses `id` to look up the extension in [`installed_extension`](data-model-users.md#installed_extension).

```json
{
  "packages": [
    {
      "file": "sleep-timer-1.0.0.zip",
      "id": "org.salokino.sleep-timer",
      "name": "Sleep Timer",
      "version": "1.0.0",
      "description": "Stops playback when the timer expires.",
      "permissions": ["playback.control", "ui.home-widget"],
      "sha256": "9010cfe5244b3ee1f88840a4204fa7af562e7050f1c065cae26ae3cc6a903a75"
    }
  ]
}
```

- `file` is a single filename ending in `.zip`, relative to the catalogue folder.
- Copy `id`, `name`, `version` and `description` exactly from the manifest. Include the same set of `permissions`. Use `[]` for an extension that requests no permissions.
- `sha256` is the digest of the complete ZIP, written as 64 lowercase hexadecimal characters. Recompute it after repackaging.

A trusted catalogue digest detects accidental or deliberate changes to the ZIP. Anyone who can replace both the ZIP and `index.json` can supply a matching digest for the replacement.

Before installing or updating from the catalogue, the host verifies the digest, then compares the five copied fields with the manifest inside the ZIP. It rejects the package if the digest or any copied field differs.

<details>
<summary>Reproduce the example checksum</summary>

On Linux, save the manifest above exactly as shown, with LF line endings and a final newline. These commands build the example ZIP with fixed timestamps and an empty WebAssembly module in place of the timer implementation.

```sh
python3 - <<'PYTHON'
from pathlib import Path
from zipfile import ZipFile, ZipInfo

with ZipFile("sleep-timer-1.0.0.zip", "w") as archive:
    archive.writestr(ZipInfo("manifest.json"), Path("manifest.json").read_bytes())
    archive.writestr(ZipInfo("timer.wasm"), bytes.fromhex("0061736d01000000"))
PYTHON
sha256sum sleep-timer-1.0.0.zip
```

</details>

## Installation checks

An admin can install from the local catalogue or select a ZIP directly. For either source, the host enforces the ZIP layout and size limits, validates the manifest against its schema, and checks that `entry` names a valid WebAssembly module compatible with the host. The same [permission approval rules](#requested-permissions) apply to both sources.

The host computes SHA-256 over the exact ZIP bytes it validates and installs. A catalogue install also requires the digest and manifest fields to match the catalogue entry. A selected ZIP needs no `index.json` and supplies no independent expected digest. On successful installation from either source, the host stores the computed digest in `installed_extension.package_sha256`.

## Updates and reinstalls

For either installation source, the host looks up the validated manifest `id`. A new ID starts a fresh installation. For an installed ID, compare the candidate version with the installed version using SemVer precedence. A release ranks above its prereleases, and build metadata does not affect precedence.

| Candidate version | Host action |
| --- | --- |
| Higher precedence | Update after validation and any required permission approval. |
| Equal precedence, matching ZIP digest | Report that the package is already installed. No reinstall is needed. |
| Equal precedence, different ZIP digest | Reject the replacement, including a package that changes only build metadata. |
| Lower precedence | Reject the downgrade. |

If validation fails or an admin declines a new permission or network domain, the host keeps the installed version, its grants and its current enabled or disabled state.

## Package rejection messages

Show the applicable message when validation rejects a first install or an update. A first install creates no installed extension. On an update, the previously installed version stays available.

| When to show the message | Translation key | English message |
| --- | --- | --- |
| The ZIP’s SHA-256 differs from the catalogue entry. | `extensions.rejection.checksumMismatch` | Couldn’t install this package. Its checksum differs from the catalogue. |
| The package fails another validation check, such as a missing or invalid manifest. | `extensions.rejection.invalidPackage` | Couldn’t install this package. Choose a valid extension package compatible with this host. |

## Lifecycle messages

Use the extension’s display name for `{name}` and its newly installed version for `{version}`. For the uninstall message, keep the display name before removing the installed record.

| State | When to show the message | Translation key | English message |
| --- | --- | --- | --- |
| Installed | Installation succeeds after package validation and permission approval. | `extensions.lifecycle.installed` | Installed {name}. |
| Configured | The extension’s settings are saved successfully. | `extensions.lifecycle.configured` | Saved settings for {name}. |
| Updated | The new version replaces the previous one after any new permissions are approved. | `extensions.lifecycle.updated` | Updated {name} to {version}. |
| Disabled | An admin turns off the extension and leaves it installed. | `extensions.lifecycle.disabled` | Disabled {name}. |
| Uninstalled | An admin removes the extension. | `extensions.lifecycle.uninstalled` | Uninstalled {name}. |
| Stopped after failure | The host disables the extension after consecutive failed calls reach the limit. | `extensions.lifecycle.stoppedAfterFailure` | {name} was disabled after repeated failures. You can keep using the media center. |

The provisional limit is three consecutive failed calls, pending measurement. See [ADR-018](../adr/018-extension-system-design.md).
