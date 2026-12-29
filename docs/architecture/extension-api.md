# Extension host API

[<-- Overview](overview.md)

**Status:** Proposed; teammate approval pending through the [pull request review](../conventions/pull-requests.md). The host is the `extensions` module of `crates/media-core`; the desktop application installs and runs extensions through `apps/desktop/src-tauri/src/extensions` (see [in the application](#in-the-application)).

This is the executable contract between the host and a guest module, ABI version 1. The [package format](extension-package.md) describes the ZIP around it. The [message schema](../../extensions/api/messages.schema.json) defines every request and result, and the [examples](../../extensions/api/examples/) are validated against it by the tests of `crates/media-core`.

## Encoding

A guest is a core WebAssembly module (`wasm32-unknown-unknown`) that exchanges UTF-8 JSON with the host through its linear memory.

WebAssembly components with WIT interfaces would give typed bindings, but they need component tooling in every guest and in the package checks. Core modules keep the ABI to four symbols, work from any language that targets WebAssembly, and can be tested with hand-written WAT, as [ADR-009](../adr/009-extension-execution.md) only requires explicit host imports.

| Symbol | Signature | Purpose |
| --- | --- | --- |
| export `memory` | | Linear memory holding all messages. |
| export `salokino_abi_version` | `() -> i32` | Returns `1`. |
| export `salokino_alloc` | `(len: i32) -> i32` | Returns the address of `len` free bytes for the host to write into. |
| export `salokino_call` | `(ptr: i32, len: i32) -> i64` | Handles one request and returns its response. |
| import `salokino.host` | `(ptr: i32, len: i32) -> i64` | Sends one request to the host and returns its response. |

An `i64` result packs a buffer as `address << 32 | length`. A request is `{"op": "...", "params": {...}}`. A response is `{"ok": result}` or `{"error": {"code": "...", "message": "..."}}`. The host writes its responses into buffers it obtains from `salokino_alloc`, so that function must not call the host.

No other import is provided, including WASI: a module that asks for one is refused at load time. A guest therefore has no filesystem, network, clock or randomness of its own.

### Versions

The host refuses a module whose `salokino_abi_version` it does not support. Version 1 can gain operations: a guest answers an operation it does not know with `unsupported`, and so does the host. A change that breaks an existing message needs a new version number.

### Instances

Every call runs in a new instance, which is discarded afterwards. Nothing in guest memory survives a call. Keep state in [storage](#host-calls) or in host timers.

## Guest operations

| Operation | Sent when | Required | Result |
| --- | --- | --- | --- |
| `lifecycle.enable` | The extension is installed, updated or enabled. | None | `null` |
| `lifecycle.disable` | Before it is disabled, updated or uninstalled. | None | `null`; a failure does not stop the change. |
| `source.list` | A viewer browses or searches the source. | Type `content-source` | A page of at most 100 items and an optional `next` cursor. |
| `source.resolve` | A viewer starts an item. | Type `content-source` | Title, media URL, attribution and optional age rating. |
| `metadata.series` | The library asks about a series. | Type `information-provider` | The series with cast and episodes, or `null` when nothing matches. |
| `widget.render` | The home screen shows the tile. | `ui.home-widget` | A [tile](#widgets) |
| `widget.action` | A viewer activates a tile action. | `ui.home-widget` | The new tile |
| `playback.event` | Playback starts, pauses, resumes, stops or ends. | `playback.events` | `null` |
| `timer.fired` | A timer set by the extension expires. | None | `null` |

The lifecycle operations are optional: `unsupported` is a valid answer. They run for the active profile, that of the admin making the change.

A provider only returns data. The host decides whether to use it, caches it, and never lets it replace a manual correction. `no match` (`null`) and errors leave existing metadata as it is.

## Host calls

| Operation | Permission | Effect |
| --- | --- | --- |
| `http.get` | `network:` grant for each destination | Returns status, final URL, content type and the body as text. |
| `storage.get`, `storage.set`, `storage.remove` | `storage` | String values under string keys, separate for each extension and profile. |
| `settings.get` | None | The configured values of this extension. |
| `library.list` | `library.read` | Library entries visible to the acting profile. |
| `playback.state` | `playback.control` or `playback.events` | Session, status, position and duration. The title is only included with `playback.events`. |
| `playback.pause`, `playback.resume`, `playback.stop` | `playback.control` | Acts on the acting profile's playback. With `session`, only if that session is still playing. |
| `timer.set`, `timer.cancel`, `timer.get` | None | See [timers](#timers). |

A permission only unlocks an operation: everything it reaches is still limited to what the acting profile may see and do.

## Errors

| Code | Meaning |
| --- | --- |
| `permission-denied` | The permission or domain grant is missing, or the profile is not allowed. |
| `invalid-request` | The request does not match the schema. |
| `not-found` | The item does not exist. |
| `unsupported` | Unknown operation. |
| `no-session` | Nothing is playing for this profile, or another session is. |
| `network` | The request failed, or the destination is forbidden whatever the grants. |
| `limit-exceeded` | A [limit](#resource-accounting) was reached. |
| `unavailable` | A provider or service cannot answer at the moment. |

A guest passes on or replaces an error from the host in its own response. An error response is a normal answer: it does not count as a failed call. The host shows its `message` to nobody but developers, and words what the viewer sees from the `code`.

## Acting profile and background calls

Each call runs for one profile: the active one, or for `timer.fired` and `playback.event` the profile that owns the timer or the playback. No call has admin rights, whoever installed the extension ([users and permissions](users-and-permissions.md)).

- The host removes items above the profile's age level from `source.list` and refuses to resolve them. Unrated items count as restricted for a child profile.
- A guest cannot name a profile. It reaches only the playback and storage of the acting one.
- Selecting another profile cancels the timers of the profile being left.

## Network

A grant names a host: `network:archive.org` covers that name only, and `network:*.archive.org` covers its subdomains only. The host:

- accepts `https` URLs on port 443, without user names or passwords;
- never connects to an IP literal, or to an address that is not globally routable, including after DNS resolution;
- follows at most 5 redirects itself, applying these rules to every destination;
- ignores system proxy settings, which would bypass the address check.

Media and artwork URLs returned by a guest follow the same rules: the host fetches them, or checks their redirects, under the grants of the extension that returned them. A player that opens a media URL makes its own connections, so the check describes the URL at the moment it was made.

## Timers

A timer is the only way to run later. `timer.set` starts or replaces the timer `id` with a delay from 1 second to 24 hours; the host then sends `timer.fired` once. Timers belong to one extension and one profile and live in the host's memory. They are cancelled by profile selection, disabling, updating, changing settings, uninstalling and quitting the application, so none survives a restart.

A timer grants nothing: what the guest does when it fires is checked like any other call. To stop only the playback that was running when the timer was set, keep its `session` (in the timer's `id` or in storage) and pass it to `playback.stop`.

## Widgets

A tile is data that the host draws with its own components, so the active theme, focus navigation and the screen reader apply. It has:

- `title`;
- one `body`: `text`, `value` (label and value), `list` (at most 10 strings), `image` (URL and required `alt`) or `countdown` (label and `remaining_ms`, which the host counts down);
- up to 6 `actions`, each with an `id` and a `label`.

There are no colours, sizes, markup or scripts. Each label must make sense when read alone, and state must be written in words, never carried by an image. The host requests the tile again after an action, after a timer of the extension fires, and when the home screen is shown. It does not announce countdown updates.

## Settings

A manifest may declare `settings`: each has a `key`, a `label`, a `type` (`boolean`, `text` or `choice` with `choices`) and a `default`. An admin edits them. The host rejects unknown keys, wrong types, text over 500 characters and choices outside the list, and returns defaults for values never set. Settings are not secrets.

## Resource accounting

| Limit | Value | Counted |
| --- | --- | --- |
| Call time | 5 s | Wall clock from the start of a call, host calls included. |
| Memory | 64 MiB | Linear memory of one instance. |
| Storage | 10 MiB | Keys and values of one extension, all profiles together. |
| Messages and HTTP bodies | 8 MiB | Each one. |
| HTTP requests | 16 | Per call, not counting redirects. |
| Timers | 8 | Per extension and profile. |
| Failures | 3 | Consecutive failed calls. |

[ADR-018](../adr/018-extension-system-design.md) records the measurements behind these values.

A call fails when the guest traps, exceeds its time or memory, or breaks the ABI (missing export, invalid address, response that does not match the schema). It does not fail because of an error response. A successful answer resets the failure count. At the limit the host disables the extension, cancels its timers and tells the user; the application keeps running. The host can also cancel a running call when the extension is disabled or removed.

## In the application

An admin manages extensions under **Settings** after entering the PIN; Rust refuses every management command otherwise (`ManageExtensions`). Home tiles are shown to every profile.

| Change | What happens |
| --- | --- |
| Install | The package is read and checked, the requested permissions are shown, and nothing is written or run until the admin accepts exactly that list. `lifecycle.enable` runs; if it fails, nothing is installed. |
| Update | The same, with new permissions marked. The old version stays until the new one has started; if it does not start, the old one is restored. Settings the new version still accepts are kept, as are stored data and a disabled state. |
| Disable | `lifecycle.disable`, then timers and running calls are cancelled. Settings and stored data are kept. |
| Configure | The values are saved and a running extension is reloaded with them, which cancels its timers. |
| Uninstall | Files, grants, settings and stored data are deleted. |

Unpacked files are under `extensions/<id>/<version>` in the application data folder and stored data under `extension-data/`. Enabled extensions are loaded at launch; one that cannot be loaded stays installed and the manager says why.

The host checks timers and the player twice a second. Playback events are derived from that look: `ended` is a playback that disappeared less than two seconds from its end, and an event shorter than the interval can be missed.

`library.list` returns scanned files that the profile may see under [parental control](users-and-permissions.md). Music is listed as `track` by its tags and follows the explicit flag instead of an age level. Podcast episodes are not listed. An extension can stop music and podcasts playing from the queue, and receives their playback events, like those of video. The application fetches a picture only if it was part of a tile, item or series shown to the active profile.

## Writing a guest in Rust

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
serde_json = "1"

[workspace] # keeps the guest out of the application's workspace
```

```rust
use serde_json::{Value, json};

#[link(wasm_import_module = "salokino")]
unsafe extern "C" {
    fn host(ptr: *const u8, len: usize) -> u64;
}

#[unsafe(no_mangle)]
pub extern "C" fn salokino_abi_version() -> i32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn salokino_alloc(len: usize) -> *mut u8 {
    // Never freed: the whole instance is discarded after the call.
    Box::leak(vec![0; len].into_boxed_slice()).as_mut_ptr()
}

/// Returns the host's `{"ok": ...}` or `{"error": ...}`.
fn call_host(op: &str, params: Value) -> Value {
    let request = json!({"op": op, "params": params}).to_string();
    unsafe {
        let packed = host(request.as_ptr(), request.len());
        let response = std::slice::from_raw_parts(
            (packed >> 32) as usize as *const u8,
            packed as u32 as usize,
        );
        serde_json::from_slice(response).unwrap()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn salokino_call(ptr: *const u8, len: usize) -> u64 {
    let request: Value =
        serde_json::from_slice(unsafe { std::slice::from_raw_parts(ptr, len) }).unwrap();
    let response = match request["op"].as_str() {
        Some("widget.render") => {
            let state = call_host("playback.state", json!({}));
            let status = state["ok"]["status"].as_str().unwrap_or("unknown");
            json!({"ok": {"title": "Player", "body": {"kind": "text", "text": status}}})
        }
        _ => json!({"error": {"code": "unsupported", "message": "unknown operation"}}),
    };
    let bytes = response.to_string().into_bytes().leak();
    (bytes.as_ptr() as u64) << 32 | bytes.len() as u64
}
```

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

Rename the `.wasm` file from `target/wasm32-unknown-unknown/release/` to the manifest's `entry` and zip it with `manifest.json`.

## Testing a guest

`media_core::extensions::Runtime` runs a guest without the application: implement the `Profiles`, `Library` and `Playback` traits with fakes, and provide a `Clock` to control timers. With the `test-support` feature, `Runtime::route_for_tests("api.tvmaze.com", address)` sends the requests for that host to a local mock server, after the usual grant checks. The feature must stay a development dependency.

The [extension guide](../guides/extension-development.md) walks through a complete example.

## The delivered extensions

| Extension ([PD-001](../project_decision/001-delivered-extensions.md)) | Grants | Operations used |
| --- | --- | --- |
| Internet Archive | `network:archive.org`, `network:*.archive.org` | `source.list`, `source.resolve`, `http.get` |
| TVmaze | `network:api.tvmaze.com`, `network:static.tvmaze.com` | `metadata.series`, `http.get` |
| Sleep timer | `playback.control`, `ui.home-widget` | `widget.render`, `widget.action`, `timer.*`, `timer.fired`, `playback.stop` |

The sources are in [`extensions/`](../../extensions/). `pnpm extensions:package` builds them and writes a catalogue to `extensions/dist/`, which an admin opens from the manager.

A content source is browsed under **Extensions**. Playing an item resolves it in Rust and records progress under `extension:<id>/<item>`; the interface never supplies an address. A source item is not in the library, so parental control judges it by the age level its source gives: a child profile sees and plays items within its level, and never unrated ones.

### Internet Archive

The extension offers only the items listed in [its source](../../extensions/internet-archive/src/lib.rs), each with the licence evidence recorded in the [demo library manifest](../../scripts/demo-library/manifest.json) ([PD-006](../project_decision/006-demo-library.md), proposed): *Tears of Steel* and *Caminandes: Llama Drama*, both CC BY 3.0. The automated tests use synthetic answers modelled on the public API. Still to do by a person, on a machine that reaches archive.org: check each item page and file name and its licence, confirm the redirect destinations, and run the installed package on the TV.

### TVmaze

The provider answers for the series of an episode file, named by the same rule as recognition, so only that title leaves the machine. A result is used only when its name matches the title; the first enabled information provider, by name, is the one asked. Precedence: the library's own title, artwork and summary, whether recognised or corrected by an admin, stay as they are; the provider fills the series summary only when there is none, and adds episode information and cast in a separate section credited to it. Answers are kept in `extension_series`, never in the library tables: a match for seven days, no match for one, and the last answer is still shown when the provider fails. Uninstalling the extension removes them. TVmaze data is licensed [CC BY-SA 4.0](https://www.tvmaze.com/api#licensing) and requires a link, shown with it. The automated tests use synthetic answers; a check against the real service is still to be done.

### Sleep timer

The tile on the home screen offers 15, 30, 60 or 90 minutes, then shows the remaining time and a cancel action. It asks only for `playback.control` and `ui.home-widget`, and uses the host's [timers](#timers): there is no background task and no network access. At expiry it stops whatever the profile that set it is then playing, including something started after the timer was set; if nothing plays, nothing happens. Disabling, updating or uninstalling the extension, selecting another profile and quitting the application cancel the timer, so a later session is never stopped by it. It is not restored after a restart.

The Internet Archive serves files by redirecting to numbered servers below `archive.org`, which cannot be listed in advance. Its extension needs the subdomain grant for that reason; confirm the current redirect destinations against the live service when building it.
