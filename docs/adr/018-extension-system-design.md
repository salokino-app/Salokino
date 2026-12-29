# ADR-018: Extension system: widgets, permissions, limits and packaging

**Status:** Accepted; limits to be defined

## Context

ADR-009 chose WebAssembly with Wasmtime. The brief asks for a system designed by the group: manifest, API, loading, permissions, isolation, and install, update, disable and uninstall without restarting or recompiling (§02-E, pp. 4-5). Four points remain open: how a Wasm module shows a widget, which permissions exist, which limits stop an extension, and what the package and the local catalog look like.

## Technology choices

Home-screen widget rendering:

* A. A declarative JSON description rendered by the host's React components: the extension returns a tile (title, text, image, value or list, optional actions) from a fixed vocabulary.
  * Pros: accessibility (focus, screen reader, contrast) is guaranteed by the host; the active theme applies; no extension code runs in the interface.
  * Cons: no free-form graphics, so a music visualizer is out of reach; the widget examples are a weather widget or a sleep timer.
* B. Extensions draw their own interface.
  * Pros: free-form rendering.
  * Cons: accessibility and focus cannot be guaranteed; a larger attack surface.

Network permission granularity:

* A. Per domain (`network:<domain>`).
* B. A single global "internet" permission.

## Decision

**Widgets: A. Network permission: A.**

* Permissions form a fixed set: `network:<domain>`, `library.read`, `playback.control`, `playback.events`, `storage` and `ui.home-widget`. They are shown and accepted at installation; everything else is refused.
* Package: a zip containing `manifest.json` and the `.wasm` module.
* Local catalog: a folder with an `index.json` listing the name, version, description, permissions and SHA-256 of each package. Installation comes from the catalog or from a chosen file.
* The message format, entry points and permission mapping are specified in the [extension host API](../architecture/extension-api.md).
* **Proposed, pending team approval:** `network:*.<domain>` grants the subdomains of a domain of at least two labels. The Internet Archive (PD-001) redirects downloads to numbered servers that exact hostnames cannot list.
* **Limits: to be defined.** Starting values: 5 s per call, 64 MB of memory, 10 MB of storage, and the extension is disabled after 3 consecutive failures, with the user informed and the media center still running.
* TODO: validate the limits after measurements; label the related issues `to define`.
