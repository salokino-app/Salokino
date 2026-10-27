# ADR-021: Themes

**Status:** To be defined

## Context

ADR-011 chose JSON theme definitions. The brief asks for a carefully designed default theme for a television screen (§02-A, p. 3) and at least two complete themes that can be swapped live: colors, typography and home-screen layout (§02-E, p. 5). The brief does not say whether the default theme is one of the two or a third one.

## Technology choices

Starting proposal, not validated and indicative only:

* Two themes only; the default theme is theme 1.
* Theme 1: dark, built for the living room, with a home screen in horizontal rows (continue watching, recently added, then films, series, music and podcasts).
* Theme 2: light and high contrast, with a grid home screen and a side menu.
* Both themes meet the 4.5:1 contrast ratio for body text and a very visible focus at 3 meters (§03-A, p. 7), checked by an automatic test on the theme JSON file (ADR-011).

## Decision

**To be defined through backlog tasks, together with the graphic charter (ADR-020).**

* TODO: create the tasks that define the two themes.
