# TODO

Everything that must be reviewed or defined once the decisions are validated. Each item points to the document it comes from.

- [ ] **TODO-1 Branding**: the name and identifiers (`com.salokino.desktop`, `com.salokino.mobile`) are in the code and a [charter](branding/charter.md) is written; a teammate still has to review it, including the logo proposal and a check at 3 m. See [PD-002](project_decision/002-product-name-and-graphic-charter.md).
- [x] **TODO-2 Documentation**: every ADR has a "Consequences" section, the stale references are fixed and the user, remote-control and extension-developer documentation is in `docs/`. Still to do by people: follow the guides end to end.
- [ ] **TODO-3 Extension limits**: measure on Windows and on the slowest target machine; the Linux measurements support 5 s per call, 64 MiB of memory, 10 MiB of storage and 3 consecutive failures. See [ADR-018](adr/018-extension-system-design.md).
- [ ] **TODO-4 Themes**: both themes are built; the team still has to approve them. See [PD-003](project_decision/003-themes.md).
- [ ] **TODO-5 15-minute test**: the bootstrap and demo scripts exist; the team still has to agree the measurement and run it. See [PD-004](project_decision/004-contributor-onboarding-15-minutes.md).
- [ ] **TODO-6 Performance budgets**: measured in a Linux container, memory over budget; measure on target computers, then adjust the budgets or the code. See [Performance](operations/performance.md).
- [ ] **TODO-7 Demo library**: review the pinned selection and licence evidence, then accept [PD-006](project_decision/006-demo-library.md).
- [ ] **TODO-8 Mobile end-to-end**: Maestro is selected ([ADR-013](adr/013-testing-and-quality-tools.md)); run the first flow on an emulator.
- [ ] **TODO-9 Bonus ideas to keep in mind**: lyrics provider as an extension ([ADR-021](adr/021-lyrics-source.md)), Android share intent ([ADR-016](adr/016-send-to-tv.md)), weather widget ([PD-001](project_decision/001-delivered-extensions.md)).
- [ ] **TODO-10 Organization**: there is no fixed specialization, so spread the issues between the 3 members.
- [x] **TODO-11 Repository files**: issue and pull request templates, the README "AI usage" section and `LICENSE` exist.
