# ADR-019: Screen reader and text input without a mouse

**Status:** Accepted (screen reader validated on Linux, Windows pending)

## Context

The brief accepts either the system screen reader (Orca, NVDA, VoiceOver) or an integrated speech synthesis (§03-A, p. 7), and a complete screen-reader path will be shown at the defense. The living-room interface must be fully usable with the arrow keys, Enter and Back, without a mouse (§02-B, p. 3), yet text must be typed in several places: search, the PIN code, and a new SMB source (address, username, password).

## Technology choices

Screen reader:

* A. System screen readers (Orca, NVDA) with careful ARIA semantics in the React interface.
  * Pros: no extra speech engine to ship; the brief accepts it.
  * Cons: support inside a fullscreen webview must be verified early (WebKitGTK with Orca, WebView2 with NVDA).
* B. Integrated speech synthesis (for example the Rust `tts` crate).
  * Pros: independent of the webview accessibility support.
  * Cons: a second speech path to build and test.

Text input:

* A. An on-screen keyboard navigable with the arrow keys, with a dedicated numeric pad for the PIN.
* B. Typing from the phone only.
* C. A physical keyboard only.

## Decision

**Screen reader: A, with B as the fallback. Text input: A, plus an optional phone field.**

* Verify early that system screen readers work in a fullscreen webview; switch to integrated speech if one of the two does not.
* The on-screen keyboard is mandatory for search, the PIN and the SMB source form. A physical keyboard is accepted when plugged in.
* A "type from the phone" field in the remote app, which sends the text to the API, is an enhancement.

## Consequences

* Every control must be reachable by focus and named; the interface runs with `role="application"`.
* Announcements on Linux depend on speech-dispatcher.
* NVDA and TalkBack have not been tried.

## Spike results (#43)

The test screen is `apps/desktop/src/A11ySpike.tsx`. It runs over the libmpv video from ADR-015 and covers library buttons, a modal "add a network source" dialog, a form with a PIN, validation errors and playback announcements. To reproduce, start Orca (`orca --replace`), run `pnpm desktop:dev`, press F for fullscreen and use Tab, Enter, Space, the arrows and Escape. Stop Orca with `pkill -x orca`, because `orca --quit` does nothing with this version.

### Linux: Orca works, with integrated speech for announcements

Tested on Parrot OS 6 (Debian 13), GNOME on X11, with Orca 48.1, AT-SPI 2.56, WebKitGTK 2.54 and speech-dispatcher 0.12 (espeak-ng). The transcripts come from Orca's `--debug-file` log.

| Check | Result |
| ----- | ------ |
| Focus changes: buttons, landmarks, lists ("Films bouton", "Library sections navigation") | OK |
| Modal dialog: title on opening, focus kept inside, Escape closes it | OK |
| Form fields with labels, including password and PIN fields | OK |
| Errors linked with `aria-invalid` and `aria-describedby`, read when the field gets focus | OK |
| Live regions (`role="status"`, `role="alert"`): playback state, error summary, "source added" | Not read by Orca, see below |
| Keyboard focus never goes to the native video area | OK (`GtkGLArea` cannot take focus) |

Findings:

* **Browse mode.** By default, Orca handles the webview as a web page in browse mode. Single letters and the arrow keys then move through the page instead of reaching the app: F did not toggle fullscreen, and typed text went to quick navigation. `role="application"` on the root element makes Orca send every key to the app. Everything must then be reachable by focus and named, which the semantic HTML already does.
* **Live regions.** WebKitGTK does not report text changes in a live region. It does report added elements, so each message is now inserted as a new element (`Announcer.tsx`). Orca still ignores these events: it handles them with its generic GTK script, not with its web script.
* **Fallback, option B, for announcements only.** The `announce` command sends each message to speech-dispatcher, the speech server Orca itself uses. Messages share Orca's voice and queue (priority `message`, so they do not cut Orca off). It speaks only while a screen reader runs. GNOME sets `ScreenReaderEnabled` on the accessibility bus only when Orca is turned on from the settings, so a running `orca` process counts too. Everything else stays with Orca.
* **Packaging.** No build dependency: the app speaks SSIP, the speech-dispatcher text protocol, over its socket. At run time it needs speech-dispatcher, which Orca already requires.
* **Remaining work.** Read the screen-reader state over D-Bus with a Rust crate instead of calling `gdbus`. Check that announcements are not spoken twice if a later Orca version reads WebKitGTK live regions.

### Windows: protocol for NVDA (not run yet)

With NVDA (record its version) and the same screen in fullscreen:

1. Tab through the library buttons: each name and role is announced.
2. Open "Add a network source": the dialog title is announced, focus stays inside, and Escape closes it and returns focus to the button.
3. Submit the empty form: "2 fields need attention." is announced. Focus moves to the address field, which is read as invalid, with its error.
4. Fill in the form and submit: "Source … added." is announced.
5. On the play/pause button, press Space: "Playing" or "Paused at …" is announced. Press the right arrow: the new position is announced.
6. Check that NVDA stays in focus mode (`role="application"`), and that F, Space and the arrows reach the app.

`announce` does nothing on Windows: WebView2 is expected to report live regions to NVDA. If step 3, 4 or 5 is silent, add a Windows speech path (for example SAPI) to `announce`.
