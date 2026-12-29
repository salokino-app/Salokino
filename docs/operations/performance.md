# Performance

The measurements asked by [ADR-022](../adr/022-performance-measurement.md). The budgets are those of the ADR and have not been changed.

## Run them

```sh
pnpm install
pnpm --filter desktop-app build
# Scan only, on Linux or Windows (Windows has not been run).
node scripts/performance/run.mjs
# Scan and interface, Linux only.
sudo apt-get install webkit2gtk-driver xvfb ffmpeg
pnpm --filter desktop-app tauri build --no-bundle
xvfb-run -a -s "-screen 0 1280x720x24" node scripts/performance/run.mjs --ui
# The same without artwork, to see what it costs in memory.
xvfb-run -a -s "-screen 0 1280x720x24" node scripts/performance/run.mjs --ui --no-posters
```

The report is written to `performance-results/` (`report.md` and `results.json`). The command exits with 1 when a budget is exceeded. The `Performance` workflow runs it on pull requests, keeps the results for 90 days and is not meant to be a required check.

## What is measured

* **Scan corpus**: `scripts/performance/generate-corpus.mjs` writes 400 films, 300 episodes and 300 tagged MP3 tracks, identical on every run (SHA-256 `83cc403a0b6c8d9bad80c5979299d83de12c42a372063fbafb98bbfb3cbc51af`). Videos are placeholders of a few bytes.
* **Scan**: the local work only (folder walk, tags, SQLite), in a release build, five runs: a first scan, a rescan with no change, a rescan after changing ten files. Online enrichment runs afterwards in the application and is not measured; it depends on the providers' rate limits.
* **Interface**: the release application, driven through WebKitWebDriver, on 999 films and one 720p H.264 clip. Every film is given a 342 x 513 cached poster, as enrichment would, without any network.
  * Start: from launching the application to the profile picker, then from choosing a profile to the first posters on home. The application is started five times, with a warm file cache.
  * Focus: from a key press to the second frame after the focus moved.
  * Scrolling: frame intervals while the grid scrolls 40 px a frame for five seconds.
  * Memory: PSS of the application and its web processes (shared pages counted once), on home, after scrolling and moving through the grid, then after ten seconds of playback. The summed resident size is given too.

## Results, 29 December 2026

**Environment: a Linux cloud container, not the target hardware.** 4 virtual Intel Xeon cores at 2.1 GHz, 16 GiB of memory, Ubuntu 24.04 (kernel 6.18), rustc 1.100.1, WebKitGTK 2.52.6, libmpv 2.2.0, Xvfb at 1280 x 720 with software rendering and no GPU. Other builds and tests ran on the machine: the one-minute load was between 7 and 17 on 4 cores, so the timings are pessimistic and vary. **Windows has not been measured**, nor has any TV-attached computer.

Each cell gives the range of the per-run medians (p95 where stated) over three runs with posters.

| Measure | Result | Budget | Verdict |
| --- | --- | --- | --- |
| Initial local scan, 1,000 files | 198 to 237 ms | < 30 s | within |
| Unchanged rescan | 4.1 to 4.8 ms | < 3 s | within |
| Rescan with 10 changed files | 6.5 to 7.9 ms | none | |
| Browse query, 700 videos | 1.7 to 2.0 ms | none | |
| Start to home, without the time to choose a profile | 1.7 to 1.8 s | < 5 s | within |
| Focus move on home | 23 to 31 ms (p95 61 to 89 ms) | < 100 ms | within |
| Focus move in the grid of 1,000 films | 32 to 52 ms (p95 46 to 98 ms) | < 100 ms | within |
| Open the grid of 1,000 films | 1.4 to 2.1 s; visible posters after 2.2 to 2.3 s | none | |
| Frame interval while scrolling the grid | 23 to 31 ms (p95 47 to 51 ms) | smooth | not smooth at 60 Hz here |
| Memory on home | 358 to 479 MiB PSS (670 to 677 MiB resident) | < 300 MB | **exceeded** |
| Memory after browsing | 770 to 792 MiB PSS | < 500 MB | **exceeded** |
| Memory during 720p playback, after browsing | 713 to 877 MiB PSS | < 500 MB | **exceeded** |

Before tiles were given smaller poster copies, the same measures on the same machine at a load of 3 to 6 were 927 to 985 MiB after browsing and 876 to 999 MiB during playback. Without posters (two runs, same earlier day): 367 to 380 MiB on home, 441 to 449 MiB after browsing and 508 to 529 MiB during playback.

## Findings

* **Fixed**: the content security policy blocked the channel Tauri uses to return bytes, so posters, album covers and extension artwork were never displayed in the built application, and every command fell back to a slower channel.
* **Reduced, memory with artwork**: the webview keeps every poster of a grid decoded, at the size it was received. Tiles now get a 185-pixel-wide copy, made by the application and kept in the `thumbnails` folder of its data (screens with a device pixel ratio of 1.5 or more get the full poster, so they save nothing). This took about 200 MiB off the 1,000-film grid. The first display of a poster also pays for making its copy.
* **Open, memory after browsing**: still well over the budget. Three ways to keep only the posters near the screen were tried: dropping off-screen `<img>` elements did not release their memory; drawing posters on canvases did (535 to 690 MiB after browsing) but focus moves in the grid went over 100 ms at p95; CSS `content-visibility` made both worse. ADR-022 expects virtualized lists and there are none. Removing off-screen rows altogether was not tried.
* **Open, memory on home**: already above 300 MB with no posters. Software rendering may account for part of it; this needs a measurement on real hardware before the budget or the code is changed.
