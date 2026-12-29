# ADR-003: Mobile framework and target platform

**Status:** Accepted

## Context

One mobile platform is required, with discovery, pairing, remote controls, media sharing, and accessibility. PWA, Ionic/Capacitor, Cordova, and simple WebView wrappers are prohibited (§02-F, pp. 5-6).

## Technology choices

* A. Kotlin with Jetpack Compose: native Android development and direct access to Android APIs; targets Android.
* B. Swift with SwiftUI: native iOS development and direct access to Apple APIs; requires a macOS development/build environment.
* C. Flutter with Dart: a cross-platform UI framework; platform integrations and accessibility must be validated on the chosen target.
* D. React Native with TypeScript: a cross-platform mobile framework; native modules may be needed for platform-specific features.

Mobile target choices: Android or iOS. For Flutter and React Native, only one target is required by the brief.

## Decision

**D. React Native with TypeScript.**

* The team already knows TypeScript and React, which are also used by the desktop frontend (ADR-001).
* Native modules are still possible where needed (mDNS, keychain, certificate pinning).

**Mobile target: Android.**

* Can be developed and built on Linux or Windows, no Mac needed.
* The APK (ADR-014) installs directly on any device, without signing constraints.
* NsdManager provides mDNS discovery; TalkBack and Accessibility Scanner are free.
* Trade-off: a wide range of devices and Android versions to test.
* iOS was rejected: builds need macOS and Xcode, and installing on a real device needs Apple signing.

## Consequences

* The remote shares TypeScript with the desktop but needs Kotlin modules for discovery, pinned TLS, the QR scanner and uploads.
* Building it needs two JDKs, the Android SDK and the NDK.
* There is no iOS application.
