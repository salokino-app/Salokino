# PD-006: Demo library

**Status:** Proposed for team review

## Context

The brief requires a legal, ready-to-use demo library: at least 10 films, one series with several episodes, 50 tracks and 3 podcasts, including deliberately difficult file names to demonstrate recognition and manual correction. A script downloads and installs it automatically, with the licence of each media (§02-G, p. 6). Only legal content is allowed: free of rights or under a free licence (§01-C, p. 2).

## Decision

The [demo library manifest](../../scripts/demo-library/manifest.json) pins the exact downloads, install paths, credits and rights evidence for [#48](https://github.com/salokino-app/Salokino/issues/48). The [manifest guide](../../scripts/demo-library/README.md) defines what the setup task installs and how to check the demos.

| Media | Selection |
| --- | --- |
| 10 films | *Tears of Steel*, *Big Buck Bunny*, *Sintel*, *Spring*, *Coffee Run*, *Elephants Dream*, *Sprite Fright*, *Wing It!*, *Glass Half*, and *The Deadline* |
| 1 series, 3 episodes | *Caminandes*: *Llama Drama*, *Gran Dillama*, and *Llamigos* |
| 50 music tracks | 49 Kevin MacLeod tracks from Incompetech and Dcoetzee's sung recording of *Twinkle, Twinkle, Little Star* with a timed `.lrc` ([ADR-021](../adr/021-lyrics-source.md)) |
| 3 podcasts | *Hacker Public Radio* episode 4180, *The Corresponding Source* episode 000, and *GNU World Order* episode 603 |

Internet Archive is the preferred film source when the exact copy has documented rights, such as the *Tears of Steel* mirror linked by Blender. The classic-film candidates *The General*, *Our Hospitality*, *Sherlock Jr.*, and *The Navigator* were replaced with Blender open movies because the rights for the reviewed copies or their soundtracks were unresolved. Minecraft music is excluded pending evidence of permitted use. [Blender's mirror listing](https://mango.blender.org/production/tears-of-steel-download-watch/) · [Internet Archive rights guidance](https://archivesupport.zendesk.com/hc/en-us/articles/360014759692-Rights)

The library includes MP4, MKV and WebM, filenames for manual correction, and a *The Deadline* fixture with selectable audio description, embedded subtitles and an external subtitle. The setup implementation in [#49](https://github.com/salokino-app/Salokino/issues/49) consumes the manifest and installs the media and credits outside version control.
