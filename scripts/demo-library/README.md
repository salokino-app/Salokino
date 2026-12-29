# Demo library manifest

[`manifest.json`](manifest.json) is the input for the [demo setup scripts](#set-up-the-demo-library). [PD-006](../../docs/project_decision/006-demo-library.md) records how the media were selected.

The 70 primary downloads total 2,093,253,431 bytes (about 2.09 GB).

## Set up the demo library

Run one command from the repository root.

| Shell | Command |
| --- | --- |
| Bash (Ubuntu) | `scripts/demo-setup.sh` |
| PowerShell (Windows 11) | `powershell -ExecutionPolicy Bypass -File scripts/demo-setup.ps1` |

The library goes to `salokino-demo` in your videos folder; pass another folder as the last argument.
Both scripts need curl; the Bash script also needs Python 3. ffmpeg builds the Deadline fixture and
the test files. Without it the Deadline film is reported as failed and no test files are generated.

| Option (Bash / PowerShell) | Effect |
| --- | --- |
| `--offline` / `-Offline` | No download: small synthetic media under the same names (needs ffmpeg). |
| `--verify` / `-Verify` | Changes nothing: checks the installed files and the media counts. |
| `--no-tests` / `-NoTests` | Skips the generated files in `tests/`. |

Each download is checked against its byte count and SHA-256 before it is installed. Running the
command again keeps what is already there and fetches what is missing. Interrupted, wrong or failed
downloads are never installed; they are listed at the end with their URL, and the exit status is 1.
The scripts delete nothing and never overwrite a file they did not write: such a file at an install
path is reported, so move it away and run again.

The last lines give the media counts. A complete library has:

| Kind | Count |
| --- | --- |
| `film` | 10/10 |
| `series-episode` | 3/3 |
| `music-track` | 50/50 |
| `podcast-episode` | 3/3 |

To test the scripts without internet access, run `python3 scripts/demo-library/test-setup.py`
(Bash) or `python3 scripts/demo-library/test-setup.py pwsh` (PowerShell). It needs ffmpeg and curl.

## Malformed and ambiguous names

With ffmpeg, `tests/names/` receives one short synthetic video for each line of
[`odd-names.tsv`](odd-names.tsv). The expected results follow the file-name rules of the library
scanner, which is not part of the `main` branch yet. Any TMDB match comes on top of these rules.

| File | Expected recognition | Correction |
| --- | --- | --- |
| `Big.Buck.Bunny.2008.1080p.mp4` | Unidentified (the year has no parentheses) | Assign *Big Buck Bunny* (2008). |
| `VID_20240101_123456.mp4` | Unidentified | None: a camera file. |
| `1920x1080 demo.mp4` | Unidentified; the resolution is not read as season and episode | None. |
| `Sintel (2010 (2).mp4` | Unidentified (unbalanced parentheses) | Assign *Sintel* (2010). |
| `(2020).mp4` | Unidentified (no title) | Assign *Coffee Run* (2020). |
| `Spring (2019) (copy).mp4` | Film *Spring* (2019) | None; a copy of a film. |
| `Caminandes - 1x02 - again.mp4` | *Caminandes*, season 1, episode 2 | None; a second file for one episode. |
| `Caminandes S01E04-E05.mp4` | *Caminandes*, season 1, episode 4 only | The second episode number is not read. |

## Network share failures

[`samba/`](samba/) runs a Samba server with Docker that shares an installed library read-only, to
exercise the failure cases of [ADR-020](../../docs/adr/020-network-share-discovery-and-failures.md).
The app cannot open network shares yet.

Share `demo`, user `demo`, password `demo-password`, SMB2 or later, on `127.0.0.1` port 1445
(change it with `SALOKINO_SMB_PORT`). This is a throwaway account for local tests.

Set `SALOKINO_DEMO_DIR` to the library folder, then start the server from
`scripts/demo-library/samba`:

```sh
export SALOKINO_DEMO_DIR="$HOME/Videos/salokino-demo"   # PowerShell: $env:SALOKINO_DEMO_DIR = "$HOME\Videos\salokino-demo"
docker compose up -d --build
```

The commands below work in Bash and PowerShell.

| Scenario | Command | Expected failure | Restore |
| --- | --- | --- | --- |
| Server hangs | `docker compose pause samba` | No answer: the connection or read times out. | `docker compose unpause samba` |
| Disconnect | `docker compose stop samba` | Connection refused or lost: source offline. | `docker compose start samba` |
| Refused credentials | `docker compose exec samba sh -c "printf 'other\nother\n' \| smbpasswd -s demo"` | `STATUS_LOGON_FAILURE` with the password above. | `docker compose up -d --force-recreate` |
| Removed share | `docker compose exec samba sh -c "sed -i 's/^\[demo\]/[gone]/' /etc/samba/smb.conf && smbcontrol all reload-config && smbcontrol smbd close-share demo"` | `STATUS_BAD_NETWORK_NAME` | `docker compose up -d --force-recreate` |
| Moved file | Rename a file in the library folder. | The file is missing at the next read or scan. | Rename it back. |

`docker compose down` removes the server. The image is built from `ubuntu:24.04`.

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
