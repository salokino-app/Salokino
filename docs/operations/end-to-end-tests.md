# End-to-end tests

## Desktop journeys

`e2e/desktop/` drives the built application through `tauri-driver` and WebKitWebDriver
([ADR-013](../adr/013-testing-and-quality-tools.md)), with keys, as a remote does. Each journey has
its own home folder, database, X server, D-Bus session and sound server with no card, and generates
its media with ffmpeg. No account or API key is needed: TMDB answers are
[recorded](../../e2e/desktop/provider.mjs), and the podcast feed is served on the local machine.

| Journey file | What it covers |
| --- | --- |
| `library.test.mjs` | Scan, recognition, posters and covers, correction, rescan, restart |
| `playback.test.mjs` | Seek, audio track, resume after a restart, next episode |
| `profiles.test.mjs` | Kids rules, parental PIN, watchlist isolation across a switch and a restart |
| `remote.test.mjs` | Pairing, wrong code, control, revocation, queue, song sent to the TV, refusals |
| `failures.test.mjs` | Source folder gone and back, unreachable share, credential vault, feed down and up |
| `extensions.test.mjs` | Refused consent, install, use, disable, enable, uninstall |

### Run them

On Ubuntu 24.04, install what the [build](../../README.md) needs, the
`wasm32-unknown-unknown` Rust target, and:

```sh
sudo apt-get install webkit2gtk-driver xvfb xdotool imagemagick dbus-x11 pulseaudio ffmpeg
cargo install tauri-driver --version 2.2.0 --locked
```

Then, from the repository root:

```sh
pnpm test:e2e                              # build, then every journey
pnpm desktop:e2e                           # every journey, against the last build
node --test e2e/desktop/profiles.test.mjs  # one journey file
```

`SALOKINO_E2E_APP` and `TAURI_DRIVER` point to another application binary or driver. A failed journey
leaves its screen, page text and application log in `e2e/artifacts/`; CI uploads that folder.

## Android journeys

The Maestro flows and their commands are in the [README](../../README.md#android). An emulator does
not receive the TV's mDNS announcement, so the flows in `apps/mobile/.maestro/tv/` need a physical
device and a running desktop application on one network.

## Manual checks

These are not automated. Record the date, the system and the result when running them.

| Check | Steps and expected result |
| --- | --- |
| Windows desktop | The journeys use Linux tools and do not run on Windows. Install the NSIS package and repeat each row of the journey table with the keyboard. |
| Phone discovery and pairing | On the same Wi-Fi, open the app, choose the TV, scan the QR code. Then pair with the typed code, comparing the fingerprint with the TV. |
| Phone reconnection | With the app connected, turn Wi-Fi off and on, then restart the desktop application. The app reconnects without pairing again. |
| Permissions on the phone | Refuse local network access, then the camera. Each message offers a way out. |
| TalkBack, Orca and NVDA | Do pairing, playback, sharing and extension installation with the screen off. |
| Real network share | Add a share, play from it, unplug the server, plug it back and retry. |
| System keychain | On a desktop session with a keyring, add a share: no vault is asked for. |
| Native dialogs and media keys | Choose folders and files with the mouse and the keyboard; use a remote's media keys during playback. |
| Real providers | With a TMDB key, scan real titles. Install the Internet Archive and TVmaze extensions. |
