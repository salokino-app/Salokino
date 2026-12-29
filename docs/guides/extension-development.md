# Write an extension

[<-- Documentation](../README.md)

This guide takes a new extension from a clean checkout to an installed, configured, updated, disabled and uninstalled package, without changing the application. The reference is the [host API](../architecture/extension-api.md) and the [package format](../architecture/extension-package.md); this page does not repeat all of it.

Extensions exist for learning and for your own use. They are installed from a file or from a catalogue folder on the same computer. There is no store, no signature and no automatic update: a catalogue's SHA-256 detects a changed file, not a hostile author.

## What an extension is

A ZIP with two files: `manifest.json` and one WebAssembly module. The module runs in a sandbox with no filesystem, network, clock or interface of its own. It exchanges JSON with the host: the host calls a [guest operation](../architecture/extension-api.md#guest-operations), and the guest may make [host calls](../architecture/extension-api.md#host-calls), each limited by the permissions an admin accepted.

| Version | Value | Changes when |
| --- | --- | --- |
| ABI | `1`, returned by `salokino_abi_version` | An existing message breaks. New operations do not change it: answer `unsupported` to one you do not know. |
| Manifest schema | [`manifest.schema.json`](../../extensions/api/manifest.schema.json) | The application is updated. Unknown fields are refused. |
| Message schema | [`messages.schema.json`](../../extensions/api/messages.schema.json) | Same ABI rule. Both directions are validated. |
| Your extension | `version` in the manifest, [SemVer](https://semver.org) | You publish. Only a higher version replaces an installed one. |

## The example

[`extensions/examples/tally`](../../extensions/examples/tally/) counts something from a tile on the home screen. An admin chooses what is counted and by how much.

| File | Content |
| --- | --- |
| `manifest.json` | Identity, permissions (`storage`, `ui.home-widget`) and two settings. |
| `src/lib.rs` | The operations `widget.render` and `widget.action`, using `settings.get` and `storage.*`. |
| `tests/tally.rs` | Offline tests with a map in place of the host. |
| `Cargo.toml`, `Cargo.lock` | A crate of its own, with locked versions. |

It uses the small [guest library](../../extensions/sdk/src/lib.rs) for the four ABI symbols. Any language that compiles to core WebAssembly works; the [host API](../architecture/extension-api.md#writing-a-guest-in-rust) shows the ABI without the library.

## Tools

Git, [rustup](https://rustup.rs) and Node.js 24. `rust-toolchain.toml` installs the `wasm32-unknown-unknown` target; otherwise run `rustup target add wasm32-unknown-unknown`. The package script has no npm dependency, so `pnpm install` is not needed. To run the application, follow [Contributing](../../CONTRIBUTING.md).

## 1. Test and build the package

From the root of a clean checkout:

```sh
cargo test --locked --manifest-path extensions/examples/tally/Cargo.toml
node scripts/package-extensions.mjs --extension extensions/examples/tally
```

The second command builds the module and writes, in `extensions/examples/tally/dist/`:

* `tally-1.0.0.zip`, the package;
* `index.json`, the catalogue, with the SHA-256 of the ZIP.

The ZIP has no timestamps, but the module can differ between machines and folders, so publish the ZIP and the `index.json` of the same build together. To check the digest, compare the `sha256` of `index.json` with `sha256sum` (Linux), `shasum -a 256` (macOS) or `Get-FileHash` (PowerShell).

## 2. Install and configure

1. Start the application (`pnpm desktop:dev`, or an installed build) and choose an admin profile.
2. Open **Settings** and enter the admin PIN.
3. Under **Extensions**, choose **Open a catalogue folder**, select `extensions/examples/tally/dist`, then **Review** next to Tally. (**Install from a file** takes the ZIP alone, without the catalogue's digest check.)
4. Read the permissions, "Keep its own data on this computer" and "Show a tile on the home screen", then **Allow and install**. Declining writes nothing.
5. Under the installed extension, type a new **What to count** and press **Save**, then pick a value of **Add at a time**, which is saved at once.

The teammate run of this guide asked by [#99](https://github.com/salokino-app/Salokino/issues/99) has not happened yet. Its commands and the install, configure, update, disable and uninstall operations were run once on Linux by its author, the latter by calling the application's commands rather than through the Settings screen.

On **Home**, the Tally tile shows the count. **Add to the tally** raises it by the configured step, **Reset the tally** sets it back to zero. Each profile has its own count.

## 3. Publish an update

An update is a new package with the same `id` and a higher `version`. This one adds a button that pauses what is playing, for example music while you browse, which needs a new permission.

In `extensions/examples/tally/manifest.json`:

```json
  "version": "1.1.0",
  "permissions": ["playback.control", "storage", "ui.home-widget"],
```

In `extensions/examples/tally/src/lib.rs`, add the action to the tile:

```rust
            {"id": "pause", "label": "Pause playback"},
```

and handle it in `action`, before the `_` arm:

```rust
        "pause" => match host("playback.pause", json!({})) {
            // Nothing playing is not a failure of the extension.
            Err(error) if error.code != "no-session" => return Err(error),
            _ => {}
        },
```

Run the two commands of step 1 again. They write `tally-1.1.0.zip` and replace `index.json`. In the application, open the catalogue folder again and **Review** version 1.1.0: "Pause, resume and stop playback" is marked **New**. After **Allow and install**, the settings and the count are still there. If you decline, version 1.0.0 keeps running.

## 4. Disable and uninstall

* **Disable Tally**: the tile leaves the home screen. Settings and the count are kept, and **Enable Tally** brings them back.
* **Uninstall Tally**, then confirm: the files, the accepted permissions, the settings and the stored data of every profile are deleted.

## Write your own

Copy the `tally` folder next to it, then change the crate name in `Cargo.toml`, the `id`, `name` and `entry` in `manifest.json` (`entry` is the crate name with `_` for `-`, plus `.wasm`) and the name used by the tests. Run `cargo generate-lockfile --manifest-path <folder>/Cargo.toml` once, then package it with `--extension <folder>`. Outside `extensions/examples/`, fix the path to the guest library in `Cargo.toml`.

| You want to | `type` | Implement | Ask for |
| --- | --- | --- | --- |
| Show a tile | `widget` | `widget.render`, `widget.action` | `ui.home-widget` |
| Offer titles to browse and play | `content-source` | `source.list`, `source.resolve` | `network:<host>` |
| Describe series | `information-provider` | `metadata.series` | `network:<host>` |
| React without an interface | `service` | `playback.event`, `timer.fired` | `playback.events` |

### Permissions and errors

Ask for the least you need: the admin reads the list, and each new entry is shown again on update. Permissions are enforced by the host on every call, so a missing one gives `permission-denied`, never partial access. A call also stays within what the acting profile may see, including age limits, and no call has admin rights. The [table of permissions](../architecture/extension-package.md#requested-permissions) and of [error codes](../architecture/extension-api.md#errors) are the reference. Return an error for what you cannot do; it is a normal answer.

### Limits and lifecycle

Each call runs in a new instance: nothing in memory survives, so keep state in `storage` or in a host [timer](../architecture/extension-api.md#timers). A call has 5 seconds, 64 MiB of memory and 16 HTTP requests; storage holds 10 MiB per extension. Three failed calls in a row (a trap, a timeout, too much memory or an invalid answer) disable the extension. The [full list](../architecture/extension-api.md#resource-accounting) is in the API.

`lifecycle.enable` runs on install, update and enable; if it fails, the change is undone. `lifecycle.disable` runs before disable, update and uninstall and cannot block them. Both may answer `unsupported`.

### Debug

* Test the logic natively, with the host as a parameter, as `tests/tally.rs` does. This needs no application and no network.
* `media_core::extensions::Runtime` runs the real module against fake profiles and playback; see [testing a guest](../architecture/extension-api.md#testing-a-guest).
* A refused package says so in the manager. The precise reason is printed by the application on its error output (`extension package rejected: ...`), so run it from a terminal.
* A guest has no logging. The `message` of an error response is for developers and is not shown to viewers: check it in a test.
* "Disabled after repeated failures": fix the cause, publish a higher version or enable it again, which resets the count.

### Compatibility and moving to a new version

Keep the `id` for good: it is how the application recognises an update and finds the stored data. The data is not migrated for you. If a new version stores something differently, read the old form and write the new one, and treat a missing or unreadable value as absent. A setting that the new manifest no longer accepts goes back to its default. Downgrades and a different file with the same version are refused.

## Delivered examples

Three extensions ship in this repository and show the other types and host calls: the [Internet Archive source](../../extensions/internet-archive/src/lib.rs), the [TVmaze information provider](../../extensions/tvmaze/src/lib.rs) and the [sleep timer](../../extensions/sleep-timer/src/lib.rs). `pnpm extensions:package` builds them.
