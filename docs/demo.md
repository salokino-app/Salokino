# Demo walkthrough

A 5 to 10 minute tour of what Salokino does today, on Linux with a keyboard only.

## Prerequisites

1. Install the build dependencies and libmpv (Ubuntu 24.04 or later): `sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libmpv-dev`. On Linux the app links the system libmpv, so `scripts/setup-libmpv.sh` is not needed. That script only downloads the Windows libmpv for cross-building the installer.
2. `pnpm install` from the repository root.
3. Optional, for posters and titles: a TMDB API key exported as `TMDB_API_KEY` in the shell that starts the app (`export TMDB_API_KEY=...`). Without it the files are still indexed, but nothing is recognized.
4. Optional, for a screen reader demo: Orca (`orca --replace`).

## Get the demo videos

```sh
scripts/demo-setup.sh              # films and Caminandes episodes into salokino-demo in your videos folder (about 1.7 GB)
scripts/demo-setup.sh --offline    # no download: small synthetic videos with the same names (needs ffmpeg)
```

Pass a folder to install somewhere else. Files already installed with the right hash are kept. The Deadline film (`video-final-v2.mkv`, with its audio description and subtitles) is built with ffmpeg, so install ffmpeg for it. With `--offline` it is generated with the same tracks. Credits of the real films are written to `ATTRIBUTION.md` in that folder.

With ffmpeg, the script also writes test files to `tests/` in that folder (pass `--no-tests` to skip them):

- `tests/films/Night of the Living Dead (1968).mp4`: a synthetic video named after a public-domain film, so TMDB recognises it (poster, year, summary) even though the content is a test pattern.
- `tests/formats/`: one short file per container and codec: MP4 H.264, MKV H.265, MKV AV1, WebM VP9, MOV, AVI MPEG-4, MPEG-TS MPEG-2, Ogg Theora, WMV and FLV. Each one must play and seek.
- `tests/formats/Corrupted - truncated.mp4`: cut in half, so it cannot play. Opening it must show an error and go back, without crashing.

Then start the app: `pnpm desktop:dev` (the first build takes a few minutes).

## Scenario

The app is driven with the arrow keys, Enter to activate and Esc (or Backspace) to go back.

1. **Add the library.** Home is empty. Choose "Add a source" (or Settings, then Choose folder), pick the `salokino-demo` folder in your videos folder (the script prints it), then Add. The scan starts and reports its progress.
2. **Recognition.** With `TMDB_API_KEY`, titles, years and posters appear as the files are recognized. Two names give no hint of the film: `film_01.mp4` and `video-final-v2.mkv` may stay unidentified.
3. **Home.** The preview at the top follows the focused tile. Move down through the rows: Continue watching, Recently added, Films, Series.
4. **Films and Series tabs.** From the tab bar, open Films. Use the filter bar (Genre, Year, Source, Sort, Show) and change the sort. Series groups the Caminandes episodes into one tile.
5. **Search.** Open the Search tab. The search field is focused: press Enter to open the on-screen keyboard, then type with the arrows and Enter, for example "bunny". Down from the last keyboard row closes it. Right Arrow from the keyboard moves to the results.
6. **Series detail.** Open Caminandes: pick a season, then an episode in the list. A film's page has Play and, once started, Resume.
7. **Play.** Play a film. It goes fullscreen with the bar shown for a few seconds. Space or Enter: pause. Left/Right: 10 s. Down/Up: 1 min.
8. **Tracks.** Play `video-final-v2.mkv` and press **T**. The menu lists audio (English, English audio description) and subtitles (English, Spanish, external Italian, Off). Arrows move in the menu and do not seek; Enter selects; Esc closes. Turn on the audio description and listen to the narration.
9. **Back.** Esc stops the video and returns to the item's page with the focus where it was.
10. **Continue watching.** Stop a film halfway. It appears in Continue watching on Home with "Resume" and plays from the saved position. Close the app, start it again: it is still there, with the same position.
10b. **Formats and errors.** Open each file of `tests/formats/`: all of them play. Then open `Corrupted - truncated.mp4`: the player reports that it cannot be played and Back works.
11. **Up next.** Play Caminandes episode 1 and seek near the end (Up, then Right). A countdown offers the next episode; Enter starts it now, Esc cancels it.
12. **Autoplay.** In Settings, the "Play the next episode automatically" button turns the countdown on or off.
13. **Accessibility test screen.** In Settings, open "Accessibility test screen" (start Orca first to hear it). Tab, Enter and Esc work in it; Back returns to Settings with the same button focused.

## Not done yet

* Profiles (the screen to switch between them).
* Phone remote control.
* Music and podcasts (the tabs say "Coming soon"; the setup script skips them).
* Downloads (the "Downloaded" filter is empty) and the full demo setup (issue #49).
