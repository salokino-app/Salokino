# ADR-030: Demo library

**Status:** To be defined

## Context

The brief requires a legal, ready-to-use demo library: at least 10 films, one series with several episodes, 50 tracks and 3 podcasts, including deliberately difficult file names to demonstrate recognition and manual correction. A script downloads and installs it automatically, with the licence of each media (§02-G, p. 6). Only legal content is allowed: free of rights or under a free licence (§01-C, p. 2).

## Technology choices

Sources to explore, with the licence checked media by media:

* Films (at least 10): the Blender Foundation open movies, plus a few public-domain films.
* Series (several episodes): a freely licensed or public-domain web series. To verify.
* Music (at least 50 tracks): ccMixter, Jamendo and Free Music Archive (filter on CC BY or CC BY-SA, verify track by track), Kevin MacLeod, Musopen.
* Podcasts (3): public feeds under a free or public-domain licence. To verify.

Need: at least one track with lyrics, in tags or in an `.lrc` file (ADR-024).

Proposed by the team and on hold: Minecraft music.

* To verify: it appears to be protected by copyright (C418, Lena Raine) and not under a free licence, which would contradict §01-C (p. 2) and the requirement to ship the licence of each media (§02-G, p. 6).

## Decision

**To be defined through a backlog task.**

* TODO: choose the media, verify every licence (including the candidate series and podcasts), and settle the Minecraft question.
