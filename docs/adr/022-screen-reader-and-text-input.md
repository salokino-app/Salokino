# ADR-022: Screen reader and text input without a mouse

**Status:** Accepted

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
