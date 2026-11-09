# PD-002: Product name and graphic charter

**Status:** Name accepted; graphic charter to be defined

## Context

The product has its own brand: "EpiKodi" is the name of the subject, not of the product. The name, logo and interface of Kodi, and any reference to Epitech, must not be reused (§01-C, p. 2). The brief expects an original name, logo and graphic charter, plus a mini charter of 1 to 2 pages (§02-A, p. 3).

The product name appears in many places: the Tauri identifier, the Android `applicationId`, the mDNS service type (`_salokino._tcp` in ADR-007), the package names and the home screen.

## Options

* A. Choose the name now.
* B. Choose the name after the organization and the backlog are in place.

The candidates and their checks are in [the name shortlist](../branding/name-shortlist.md). Whether the repository can keep the name "EpiKodi" is not stated by the brief.

## Decision

**The product name is Salokino.** The technical identifier is `salokino` (lowercase, ASCII, 8 characters), used for the mDNS service type `_salokino._tcp`, the Tauri identifier, the Android `applicationId` and the package names.

* The charter and the themes (PD-003) depend on the name.
* The checks in app stores, trademark databases and domain names are still to be done (see the name shortlist).
* TODO: decide the repository name, then write the mini charter (1 to 2 pages).
