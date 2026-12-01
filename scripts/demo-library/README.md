# Demo library manifest

[`manifest.json`](manifest.json) is the input for [demo setup (#49)](https://github.com/salokino-app/Salokino/issues/49). [PD-006](../../docs/project_decision/006-demo-library.md) records how the media were selected.

The 70 primary downloads total 2,093,253,431 bytes (about 2.09 GB).

## Manifest version 1

- Each `items` entry is one film, series episode, music track, or podcast episode. Its `installPath` is relative to the library root. The `series` fields group and order episodes. The `podcast` fields identify the show, RSS feed and selected episode.
- Each remote file has an HTTPS `url`, byte count and SHA-256 for the exact download. Verify these before installing it. If `archiveMember` is present, extract that member after checking the ZIP. Copy the lyrics file from its `repoPath`, relative to this directory.
- If the Internet Archive download of *Tears of Steel* fails, use its `alternate` from Blender. Verify the ZIP against the alternate record, then verify the extracted WebM against the primary record before installing it.
- Keep the item and component attribution with the installed library. Each credit is accompanied by the original source, the licence or public-domain evidence, and any changes made for the demo. Preserve the films' end credits.

## Playback and recognition checks

| Demo | Installed fixture | Expected result |
| --- | --- | --- |
| Video containers | `films/Big Buck Bunny (2008).mp4`, `films/video-final-v2.mkv`, `films/Tears of Steel (2012).webm` | Each opens and seeks in the player. |
| Film correction | `films/film_01.mp4`, `films/video-final-v2.mkv` | These names omit the film title. Use manual correction to assign *Spring* (2019) and *The Deadline* (2018), respectively, if the scanner leaves them unidentified or guesses incorrectly. |
| Series recognition | The three files under `series/Caminandes/` | Recognize one series, season 1, episodes 1–3 in order. Both `S01E02` and `1x03` refer to this season. |
| Track selection | `films/video-final-v2.mkv` and its sibling `.srt` | Select standard English audio or English audio description. Switch between embedded English and Spanish subtitles, the external Italian subtitles, and Off. Listen for narration over the matching shots. |
| Timed lyrics | `music/Twinkle Twinkle Little Star.ogg` and its sibling `.lrc` | Show the lyrics for the sung track and update the highlighted line after seeking. For example, seek to 28 seconds to pick up “Then you show your little light”. |
| Podcast feeds | Three shows from the manifest and one pinned episode per show | Each feed identifies the expected show and each pinned download plays. |

## The Deadline fixture

The `deadline-mkv` recipe consumes the five files in the film entry. In a temporary working directory, save those inputs under their upstream basenames, then run:

```sh
ffmpeg -i deadline.mp4 -i deadline_desc.mp4 -i deadline_captions_en.vtt -i deadline_captions_es.vtt \
  -map 0:v:0 -map 0:a:0 -map 1:a:0 -map 2:s:0 -map 3:s:0 -map_metadata -1 \
  -c:v copy -c:a copy -c:s srt \
  -metadata:s:a:0 language=eng -metadata:s:a:0 title=English -disposition:a:0 default \
  -metadata:s:a:1 language=eng -metadata:s:a:1 "title=English audio description" -disposition:a:1 visual_impaired \
  -metadata:s:s:0 language=eng -metadata:s:s:1 language=spa -disposition:s 0 \
  video-final-v2.mkv
ffmpeg -i deadline_captions_it.vtt video-final-v2.srt
```

Install both outputs under `films/` with those names. The MKV uses the original picture and audio, the pre-mixed described audio from Able Player, and two subtitle tracks converted to SubRip. The Italian sidecar is converted to SubRip separately. Credit the original film and Able Player's accessibility work and identify the remux and subtitle conversion in the attribution.
