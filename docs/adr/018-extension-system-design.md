# ADR-018: Extension system: widgets, permissions, limits and packaging

**Status:** Accepted; limits measured on Linux only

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
* **Limits:** 5 s per call, 64 MiB of memory, 10 MiB of storage, and the extension is disabled after 3 consecutive failures, with the user informed and the media center still running. They are confirmed on Linux only; see the measurements.

## Consequences

* Extensions cannot draw their own interface or reach the file system.
* The subdomain grant and the ABI are still to be approved by the team.
* Limits are measured on Linux only.

## Measurements

Measured with `crates/media-core/examples/measure_extensions.rs` in release mode, on one Linux container (4 virtual CPUs of an Intel Xeon at 2.60 GHz, 15 GiB of memory, Wasmtime 47), with a 96 KB Rust guest and a local HTTP server. Windows and the slowest target machine were not measured. Ranges cover three runs.

| Measure | Result |
| --- | --- |
| Loading (compiling and checking) the module | 48 to 93 ms |
| One call with one host call, new instance included | median 0.05 ms, 99th percentile 0.15 ms |
| Series of 200 episodes (0.1 MB of JSON): smallest memory limit, time | 2 MiB, 3 to 4 ms |
| Series of 2,000 episodes (1.1 MB) | 8 MiB, 20 to 24 ms |
| Series of 10,000 episodes (5.7 MB), the most the API accepts | 33 MiB, 83 to 104 ms |
| Endless loop under the 5 s limit | stopped after 5.003 to 5.005 s |
| One `storage.set` of 1 MiB / 7 MiB | about 4 ms / 25 to 30 ms |

* **Memory, 64 MiB:** about twice what the largest accepted series needs.
* **Time, 5 s:** the computation measured stays far below; the margin is for provider latency, which was not measured against the real services.
* **Storage, 10 MiB:** each write rewrites the extension's file, which stays well within the call time at this size. The limit is a policy choice, not a performance one.
* **3 failures:** a policy choice; no measurement applies.
