# ADR-019: Delivered extensions

**Status:** Accepted

## Context

The brief requires three delivered extensions of different types: a content source, an information provider, and a widget or service of our choice (§02-E, p. 5).

## Technology choices

Content source:

* A. A catalog of public-domain films from the Internet Archive (`network:archive.org`).
  * Pros: real content, free, no API key.
  * Cons: depends on an external service; tests must use recorded responses.

Information provider:

* A. TVmaze for series: summaries, cast and episodes.
  * Pros: no API key; keeps the repository free of secrets and the 15-minute test simple (ADR-025).
  * Cons: attribution must be displayed.

Widget or service:

* A. A sleep timer (`playback.control` and `ui.home-widget`, no network).
  * Pros: simple to test; shows the permission model well.
* B. A weather widget (Open-Meteo, no API key).
  * Pros: shows a network permission.
  * Cons: the content source already shows it; kept as a bonus.

## Decision

**A for each type.**

* Content source: Internet Archive public-domain films.
* Information provider: TVmaze, with attribution displayed.
* Widget or service: sleep timer. The weather widget remains a bonus.
