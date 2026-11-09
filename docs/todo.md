# TODO

Everything that must be reviewed or defined once the decisions are validated. Each item points to the document it comes from.

- [ ] **TODO-1 Branding**: the product name is decided (Salokino); still to do: the repository name, the app identifiers (Tauri identifier, Android `applicationId`, package names, all based on `salokino`) when the apps are created, and a 1 to 2 page mini charter. See [PD-002](project_decision/002-product-name-and-graphic-charter.md).
- [ ] **TODO-2 Documentation**: add a "Consequences" section to every ADR (required by the brief, §03-C, p. 10); fix the inconsistencies in the decision records (ADR-013 refers to an open point of ADR-001 that is decided; ADR-012 and ADR-014 still list macOS and iOS options); write the user, remote-control and extension-developer documentation in `docs/`.
- [ ] **TODO-3 Extension limits**: adjust the stop limits (5 s per call, 64 MB of memory, 10 MB of storage, 3 consecutive failures) after measurements. Label `to define`. See [ADR-018](adr/018-extension-system-design.md).
- [ ] **TODO-4 Themes**: define the two themes, the default theme being one of them, through backlog tasks. See [PD-003](project_decision/003-themes.md).
- [ ] **TODO-5 15-minute test**: to discuss as a team (bootstrap per operating system, demo metadata cache, expected build time to state in the README). Compile time is not counted in the 15 minutes. See [PD-004](project_decision/004-contributor-onboarding-15-minutes.md).
- [ ] **TODO-6 Performance budgets**: adjust the numbers (scan, rescan, focus, memory, startup) after measurements. See [ADR-022](adr/022-performance-measurement.md).
- [ ] **TODO-7 Demo library**: choose at least 10 films, a series, 50 tracks and 3 podcasts, with at least one sung track with lyrics; verify the licence of every media; settle the Minecraft music question. See [PD-006](project_decision/006-demo-library.md).
- [ ] **TODO-8 Open technical decisions**: Rust server framework (axum, actix-web or warp, ADR-006), mobile end-to-end tool (Detox or Maestro, ADR-013), SMB client in Rust (`libsmbclient` binding or a pure-Rust crate, ADR-005).
- [ ] **TODO-9 Bonus ideas to keep in mind**: lyrics provider as an extension ([ADR-021](adr/021-lyrics-source.md)), Android share intent ([ADR-016](adr/016-send-to-tv.md)), weather widget ([PD-001](project_decision/001-delivered-extensions.md)).
- [ ] **TODO-10 Organization**: there is no fixed specialization, so spread the issues between the 3 members.
- [ ] **TODO-11 Repository files**: issue template (goal, acceptance criteria, dependencies), pull request template with an "AI used on this PR" checkbox, README "AI usage" section, `LICENSE` (GPL-3.0, [ADR-023](adr/023-repository-licence.md)).
