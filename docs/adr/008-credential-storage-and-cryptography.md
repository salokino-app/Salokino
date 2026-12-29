# ADR-008: Credential storage and cryptography libraries

**Status:** Accepted

## Context

Share credentials must never be stored in plaintext. Pairing credentials and parental-control codes also require protection (§02-B/C, p. 3; §03-B, p. 8).

## Technology choices

Credential-storage options:

* A. Cross-platform OS-keychain abstraction: for example, QtKeychain if Qt is chosen; reduces platform-specific code but depends on available OS backends.
  * With the chosen stack: QtKeychain does not apply; the Rust equivalent is the `keyring` crate (Secret Service on Linux, Windows Credential Manager, macOS Keychain).
  * Pros: one API for all desktop targets; secrets are protected by the user's OS session.
  * Cons: on Linux it needs a running Secret Service (GNOME Keyring, KWallet), which minimal or kiosk-style setups may lack, so a fallback is needed.
* B. Direct platform APIs: Linux Secret Service/KWallet, Windows Credential Store, Apple Keychain, and Android Keystore-backed encryption; requires separate platform implementations.
  * Pros: full control over each platform's features.
  * Cons: several implementations to write and test, for the same result as option A.
* C. An encrypted application vault unlocked by a user-supplied secret: provides application-managed storage; adds unlocking, recovery, and key-management work.
  * Pros: works the same everywhere, without OS services; Tauri's Stronghold plugin is an existing implementation.
  * Cons: the user must type a master password, which is awkward on a TV with a remote; a forgotten password loses every stored credential.

On mobile: whatever the desktop choice, the React Native app stores its pairing token in the iOS Keychain or Android Keystore through a native module (for example `react-native-keychain`).

Cryptography-library options:

* libsodium: a dedicated library for operations such as password hashing and secure random generation.
  * Pros: Argon2id for hashing parental-control codes and pairing secrets, secure random generation, authenticated encryption, with an API that is hard to misuse.
  * Cons: a native dependency to build and ship for each target; Rust bindings are thinner than the pure-Rust alternative below.
* Platform cryptographic APIs: use each operating system's facilities; available algorithms and bindings must be checked across the chosen targets.
  * Pros: no additional dependency on Windows and Apple platforms.
  * Cons: Linux has no single platform crypto API; memory-hard password hashing such as Argon2 is usually missing; different code per platform.
* Pure-Rust alternative: the RustCrypto crates (`argon2`, `chacha20poly1305`, etc.) together with `rand` cover the same needs without any native dependency.

## Decision

**Credential storage: A. `keyring` crate, with C. an encrypted vault as fallback.**

* One API for Linux (Secret Service) and Windows (Credential Manager); secrets are protected by the user's OS session.
* If no Secret Service is running on Linux, the app falls back to an encrypted vault unlocked by a master password, so credentials are never stored in plaintext.
* On mobile, the pairing token goes in the Android Keystore through a native module.

**Cryptography: pure-Rust RustCrypto crates (`argon2`, `chacha20poly1305`, …) with `rand`.**

* Covers the same needs as libsodium (Argon2id hashing, encryption, secure random) without a native dependency to build and ship.

## Consequences

* Without a keyring the user must create and unlock a vault; a lost master password means entering the source logins again.
* Windows Credential Manager and the Android Keystore have not been exercised on a device.
