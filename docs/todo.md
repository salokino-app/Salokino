# TODO

Everything that must be reviewed or defined once the decisions are validated. Each item points to the document it comes from.

- [ ] **TODO-1 Branding**: product name, repository name and a 1 to 2 page mini charter. It impacts `_epikodi._tcp` (ADR-007), the Tauri identifier, the Android `applicationId` and the package names. See [ADR-020](adr/020-product-name-and-graphic-charter.md).
- [ ] **TODO-2 Documentation**: add a "Consequences" section to every ADR (required by the brief, §03-C, p. 10); fix the inconsistencies found in the wiki (ADR-013 refers to an open point of ADR-001 that is decided; ADR-012 and ADR-014 still list macOS and iOS options); write the user, remote-control and extension-developer documentation; decide what happens to the wiki once these files are merged.
- [ ] **TODO-3 Extension limits**: adjust the stop limits (5 s per call, 64 MB of memory, 10 MB of storage, 3 consecutive failures) after measurements. Label `to define`. See [ADR-018](adr/018-extension-system-design.md).
- [ ] **TODO-4 Themes**: define the two themes, the default theme being one of them, through backlog tasks. See [ADR-021](adr/021-themes.md).
- [ ] **TODO-5 15-minute test**: to discuss as a team (bootstrap per operating system, demo metadata cache, expected build time to state in the README). Compile time is not counted in the 15 minutes. See [ADR-025](adr/025-contributor-onboarding-15-minutes.md).
- [ ] **TODO-6 Performance budgets**: adjust the numbers (scan, rescan, focus, memory, startup) after measurements. See [ADR-026](adr/026-performance-measurement.md).
- [ ] **TODO-7 Demo library**: choose at least 10 films, a series, 50 tracks and 3 podcasts, with at least one sung track with lyrics; verify the licence of every media; settle the Minecraft music question. See [ADR-030](adr/030-demo-library.md).
- [ ] **TODO-8 Open technical decisions**: Rust server framework (axum, actix-web or warp, ADR-006), mobile end-to-end tool (Detox or Maestro, ADR-013), SMB client in Rust (`libsmbclient` binding or a pure-Rust crate, ADR-005).
- [ ] **TODO-9 Bonus ideas to keep in mind**: lyrics provider as an extension ([ADR-024](adr/024-lyrics-source.md)), Android share intent ([ADR-016](adr/016-send-to-tv.md)), weather widget ([ADR-019](adr/019-delivered-extensions.md)).
- [ ] **TODO-10 Organization**: there is no fixed specialization, so spread the issues between the 3 members; merge the content of the wiki Home page, which was not available when these files were written.
- [ ] **TODO-11 Repository files**: issue template (goal, acceptance criteria, dependencies), pull request template with an "AI used on this PR" checkbox, README "AI usage" section, `LICENSE` (GPL-3.0, [ADR-027](adr/027-repository-licence.md)), `CONTRIBUTING.md`.
