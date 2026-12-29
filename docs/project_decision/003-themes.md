# PD-003: Themes

**Status:** Proposed, awaiting team approval

## Context

ADR-011 chose JSON theme definitions. The brief asks for a carefully designed default theme for a television screen (§02-A, p. 3) and at least two complete themes that can be swapped live: colors, typography and home-screen layout (§02-E, p. 5). The brief does not say whether the default theme is one of the two or a third one.

## Options

Starting proposal, not validated and indicative only:

* Two themes only; the default theme is theme 1.
* Theme 1: dark, built for the living room, with a home screen in horizontal rows (continue watching, recently added, then films, series, music and podcasts).
* Theme 2: light and high contrast, with a grid home screen and a side menu.
* Both themes meet the 4.5:1 contrast ratio for body text and a very visible focus at 3 meters (§03-A, p. 7), checked by an automatic test on the theme JSON file (ADR-011).

## Decision

**Proposed, awaiting team approval (not decided).** Two complete designs, the dark one being the installation default:

| Design | Home | Navigation | Font | Definition |
|---|---|---|---|---|
| Salokino Dark (default) | Preview panel and horizontal rows | Top bar | Inter | `themes/dark.json` |
| Salokino Light | Grid | Side menu | Atkinson Hyperlegible | `themes/light.json` |

The format, the contrast rules and the states shared by both designs are in [Themes](../architecture/themes.md); the colours are in the [graphic charter](../branding/charter.md).

* TODO (team): approve or change the two designs and the default, then update this status.
