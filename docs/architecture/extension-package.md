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
