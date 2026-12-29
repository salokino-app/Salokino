# Salokino documentation

Project documentation is maintained in the repository's `docs/` directory, the source of truth following migration from the wiki. Propose updates through pull requests; see [Contributing](../CONTRIBUTING.md).

## Planning and open work

* [Delivery coverage](coverage.md): what each requirement and issue has as evidence, and what remains.
* [Planning](planning.md): calendar, milestones, constraints and proposed epics.
* [Open work](todo.md): decisions to review, details to define and backlog preparation.

## Decisions

* [Architecture decisions](adr/README.md): 24 technical records covering the applications, media, networking, extensions and delivery.
* [Project decisions](project_decision/README.md): six records covering delivered extensions, branding, themes, onboarding, language and the demo library.

Each index lists the decision status and summary. ADRs use the `ADR` prefix; project decisions use `PD`.

## Architecture

* [Overview](architecture/overview.md): components, interfaces and application flows.
* [How it works](architecture/implementation.md): scanning, recognition, caches, playback, profiles, downloads, permissions, remote, Android, extensions and native dependencies.
* [Database schema](architecture/database.md): tables, fields and migrations as implemented.
* [Extension package](architecture/extension-package.md) and [host API](architecture/extension-api.md).
* [Text size, motion and states](architecture/accessibility.md): accessibility preferences and how they were checked.
* [Remote control API](architecture/api-reference.md) covers HTTPS commands, WebSocket events and curl examples.
* [Pair a phone with a TV](architecture/api-pairing.md) covers discovery, certificate verification, device tokens and revocation.
* [Repository layout](architecture/repository-layout.md): folder roles, workspaces and naming rules.
* [Subtitles and audio description](architecture/subtitles.md): appearance controls, persistence and track labels.
* [Themes](architecture/themes.md): the data-only theme format, its validation and the two proposed designs.

## Operations

* [Build, test and release](operations/development.md): bootstrap, tests, CI, releases, installation and update.
* [Performance](operations/performance.md): how scanning, responsiveness and memory are measured, and the latest results.

## Legal

* [Licence and provider obligations](legal/obligations.md): what is shipped, what it asks for and what is still open.
* [Dependency inventory](legal/dependencies.md): generated from the lockfiles.

## Guides

* [User guide](guides/user-guide.md): desktop app and Android remote, with screenshots.
* [Troubleshooting and FAQ](guides/troubleshooting.md): offline sources, credentials, providers, pairing, extensions.
* [Write an extension](guides/extension-development.md): a complete example, from a clean checkout to an installed package.

## Design

* [Wireframes](design/README.md): every screen of the TV app and of the phone remote, with the keys of each screen.

## Team conventions

* [Branches](conventions/branches.md)
* [Commits](conventions/commits.md)
* [Pull requests](conventions/pull-requests.md)
* [Scrumban](conventions/scrumban.md)
* [AI usage](conventions/ai-usage.md)
