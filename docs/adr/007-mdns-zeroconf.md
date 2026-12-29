# ADR-007: mDNS/Zeroconf implementation

**Status:** Accepted

## Context

Automatic local discovery through mDNS/Zeroconf is required. The implementation remains open; manual address entry alone cannot replace discovery (§02-F, p. 5).

## Technology choices

The desktop application advertises a service (`_salokino._tcp`, see PD-002) and the mobile app browses for it. Because ADR-003 chose React Native, the mobile side always uses the platform's native API (NsdManager on Android, Bonjour on iOS) through a community package or a project-owned native module. The real choice is on the desktop side.

* A. Platform-native services: Avahi on Linux, Windows DNS Service Discovery APIs on Windows, Bonjour on macOS/iOS, and Android NsdManager on Android. Requires platform adapters for the selected targets.
  * Pros: cooperates with the system's own responder, so there is no conflict on UDP port 5353; the most reliable behavior on each OS.
  * Cons: one Rust adapter per desktop OS (Avahi over D-Bus, Windows APIs, or Bonjour); Avahi must be installed and running on Linux.
* B. A cross-platform mDNS/DNS-SD library: shares discovery code across desktop targets; supported platforms, maintenance, and behavior alongside system discovery services need evaluation.
  * Pros: one desktop implementation in Rust (for example the pure-Rust `mdns-sd` crate), no system dependency.
  * Cons: runs its own responder next to the system's (Avahi, Bonjour), which must be tested; the Windows firewall may block it.
  * Note: does not cover mobile, so with React Native this effectively becomes option C.
* C. A hybrid implementation: a cross-platform desktop library with native discovery APIs on mobile; combines a shared desktop implementation with platform-specific mobile integration.
  * Pros: one Rust implementation on desktop and the most reliable API on mobile.
  * Cons: same desktop caveats as option B.

## Decision

**A. Platform-native services.**

* The most reliable behavior on each OS, since it uses the responder the system already runs.
* Only two desktop adapters are needed with the chosen targets (ADR-001): Avahi on Linux and the Windows DNS-SD APIs.
* Mobile uses Android NsdManager (ADR-003).

## Consequences

* Discovery depends on Avahi on Linux and the DNS-SD service on Windows; without it the phone cannot list the TV.
* The Windows adapter has been compiled but never run.
