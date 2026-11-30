# Extension package

## Manifest

Every extension ships a `manifest.json`. The media center uses its `id` to recognize the same extension across updates. Choose a stable, lowercase reverse-domain identifier such as `org.salokino.sleep-timer`. The `name` is the label users see and can change between releases. The installed extension record stores the identifier, display name and SemVer version. See the [users and profiles data model](data-model-users.md#installed_extension).

Use `content-source` for a content source, `information-provider` for an information provider, `widget` for a home-screen widget and `service` for a service. Set `entry` to the case-sensitive filename of the WebAssembly module at the ZIP root. List each requested permission once, or use `[]` if the extension needs none. A network request in the manifest names one domain, for example `network:archive.org`. See [ADR-018](../adr/018-extension-system-design.md).

### JSON Schema (Draft 2020-12)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Salokino extension manifest",
  "type": "object",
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
            "description": "The network: prefix followed by a lowercase DNS hostname.",
            "pattern": "^network:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)*$"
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

## Requested permissions

At installation, the media center shows the permissions from the manifest to an admin for approval. If the admin declines, the extension stays inactive. If an update requests a new permission or network domain, the installed version remains in place until an admin approves the addition. See the [installation flow](flows.md) and the [permission data model](data-model-users.md#extension_permission).

For each host call, Rust checks both the extension’s grants and the acting user’s access. It refuses calls that lack either authorization. For example, a library read by a child profile still applies that profile’s age restrictions. Background calls receive no admin privileges from the installer. See [users and permissions](users-and-permissions.md).

| Manifest permission | What it allows | What it refuses |
| --- | --- | --- |
| `network:<domain>` | Make requests through the host to the named domain, such as `archive.org`. | Requests to any other hostname, including a subdomain or redirect destination, require a separate grant. |
| `library.read` | Read library entries visible to the acting user, such as a film’s title. | Editing an entry or reading a film hidden from that profile. |
| `playback.control` | Control the current playback session, for example to stop a film when a sleep timer expires. | Subscribing to playback events requires `playback.events`. |
| `playback.events` | Receive playback notifications, such as a track ending. | Pausing or stopping playback requires `playback.control`. |
| `storage` | Read and write the extension’s own persistent data within its storage quota. | Reading another extension’s data or opening arbitrary files on the device. |
| `ui.home-widget` | Supply a declarative home-screen tile for the host to render. | Running extension code in the interface. A tile action that controls playback also requires `playback.control`. |

## ZIP layout

Place `manifest.json` and the compiled WebAssembly module at the root of the ZIP. The sleep timer archive below pairs a manifest declaring `"entry": "timer.wasm"` with its module.

```text
sleep-timer-1.0.0.zip
├── manifest.json
└── timer.wasm
```

The host validates the root manifest against the schema above, then looks up the exact filename in `entry`. Each required filename must identify one file. A missing or duplicate match rejects the package before activation. For example, if the archive contains only `Timer.wasm` or only `modules/timer.wasm` alongside that manifest, the lookup for `timer.wasm` fails.

## Local catalogue

A catalogue folder holds `index.json` alongside the ZIPs it lists. The index is a JSON object with a required `packages` array. Each element describes one ZIP file and requires all six fields below. An empty catalogue is `{"packages": []}`.

| Field | JSON type | Meaning |
| --- | --- | --- |
| `file` | string | The ZIP filename relative to the folder containing `index.json`, for example `sleep-timer-1.0.0.zip`. Use a single filename ending in `.zip` with no directory components. |
| `name` | string | Display name from the packaged manifest. |
| `version` | string | SemVer version from the packaged manifest. |
| `description` | string | Description from the packaged manifest. |
| `permissions` | array of strings | The same set of requested permissions as the manifest, each listed once. Use `[]` for an extension that requests none. |
| `sha256` | string | SHA-256 digest of the complete ZIP file as stored on disk, encoded as 64 lowercase hexadecimal characters. Recompute it after repackaging. |

When installing or updating from the catalogue, the host reads the selected ZIP and verifies its digest against `sha256` before unpacking it. It rejects the package if the digest is missing, malformed or different. It then validates the packaged manifest and checks its name, version, description and requested permissions against the listing. A mismatch prevents installation or update.
