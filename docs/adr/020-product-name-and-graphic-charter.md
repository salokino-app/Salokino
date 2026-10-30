# ADR-020: Product name and graphic charter

**Status:** To be defined

## Context

The product has its own brand: "EpiKodi" is the name of the subject, not of the product. The name, logo and interface of Kodi, and any reference to Epitech, must not be reused (§01-C, p. 2). The brief expects an original name, logo and graphic charter, plus a mini charter of 1 to 2 pages (§02-A, p. 3).

The product name will appear in many places: the Tauri identifier, the Android `applicationId`, the mDNS service type (`_epikodi._tcp` in ADR-007), the package names and the home screen.

## Technology choices

* A. Choose the name now.
* B. Choose the name after the organization and the backlog are in place.

Whether the repository can keep the name "EpiKodi" is not stated by the brief.

## Decision

**B. Deferred until after the organization and the backlog.**

* The charter and the themes (ADR-021) depend on the name.
* TODO: choose the product name, decide the repository name, then write the mini charter (1 to 2 pages).
* TODO: replace the `_epikodi._tcp` placeholder in ADR-007.
