# Salokino user guide

For the desktop media centre (Linux and Windows) and the Android remote. Problems and recovery are in [Troubleshooting and FAQ](troubleshooting.md).

The screenshots are of the Linux build with a synthetic library made for this guide: the titles, posters, summaries, music, lyrics and podcast are invented. There are no screenshots of the Android app yet, and none of the Windows build.

* Desktop: [install](#install) · [keys](#keys-and-remote) · [first start and profiles](#first-start-and-profiles) · [sources](#sources) · [browse and search](#browse-and-search) · [corrections](#correct-recognition) · [watch](#watch) · [lists](#watchlist-favourites-and-playlists) · [music and podcasts](#music-and-podcasts) · [downloads](#offline-downloads) · [parental controls](#parental-controls) · [themes and accessibility](#themes-text-size-and-motion) · [extensions](#extensions)
* Phone: [pair](#pair-a-phone) · [remote](#use-the-phone-remote) · [send a link or a song](#send-a-link-or-a-song)

## Install

Releases are published on the [GitHub releases page](https://github.com/salokino-app/Salokino/releases) with a Linux AppImage, a Windows installer and an Android APK.

* **Linux**: make the AppImage executable (`chmod +x Salokino_*.AppImage`) and run it. It needs glibc 2.39 or later (Ubuntu 24.04, Debian 13, Fedora 40).
* **Windows 11**: run the `-setup.exe`. It is not code-signed, so SmartScreen may warn: choose **More info**, then **Run anyway**.
* **Android 7.0 or later**: open the `.apk` on the phone and allow your browser or file manager to install it.

Posters, summaries and age ratings of films and series come from TMDB and need your own API key: set `TMDB_API_KEY` in the environment that starts the desktop app. Without it, files are listed by name and the title is what you read from the file.

## Keys and remote

Everything works with a keyboard or a remote that sends the same keys.

| Key | Outside the player | In the player |
| --- | --- | --- |
| Arrows | Move the focus | Left or Right: 10 seconds. Down or Up: 1 minute back or forward |
| Enter | Choose the focused item | Play or pause (also Space and Play/Pause) |
| Escape, Backspace, Back | Go back one step | Leave the player |
| T | | Open or close the audio and subtitle menu |

Text fields show **Press Enter to type**: Enter opens an on-screen keyboard (a number pad for a PIN). A physical keyboard types directly. **Done** keeps the text; Down from the last row keeps it and moves on. Back erases one character, and on an empty field closes the keyboard.

## First start and profiles

The first start asks for a name and a 4-digit PIN. This profile is the admin: it adds sources, manages the other profiles, extensions, downloads and phones.

![Form titled Create the first profile with the fields Profile name, Admin PIN (4 digits) and Repeat the PIN, and a Create profile button.](images/first-profile.png)

![The same form with "Alex" typed and the on-screen keyboard of letters, digits, Shift, Space, Erase and Done open under the name field.](images/on-screen-keyboard.png)

A **recovery code** is shown once. The window stays until you choose **I wrote it down** (Back does not close it). Write the code down: it replaces a forgotten admin PIN (**Forgot the PIN?** in the PIN window), after which a new code is shown.

At every start, and from the profile name in the top bar, **Who's watching?** lists the profiles. Progress, history, lists, playlists, downloads, theme, text size and subtitle appearance belong to the profile.

![The Who's watching screen with two tiles: Alex, marked "in use", and Sam.](images/profile-picker.png)

Admins add, rename, disable and delete profiles under **Settings**, **Unlock admin settings**, **Profiles**. Deleting a profile deletes its progress and history. Every profile can set its own PIN under **Settings** (**Lock my profile with a PIN**, or **Change my PIN**). After five wrong tries, wait one minute. The admin settings close when you leave Settings, or after ten minutes without use.

![Settings showing the profiles Alex (Admin, in use) and Sam (Viewer, kids up to 7+) with Rename, role, Disable, Kids rules, Set PIN and Delete buttons, then credential storage and the phone remote.](images/settings-profiles.png)

## Sources

A source is a folder or a network share that Salokino scans. In **Settings**, unlock the admin settings and go to **Sources**.

* **Folder**: give a name, **Choose folder**, then **Add source**.
* **SMB share** (NAS, Windows or Samba): under **Add a network share (SMB)**, **Search for servers** or type the server, then the share, user name and password. A user name is required: guest access is not supported.

Scanning starts at once. **Rescan** reads changes; **Remove** takes the source out of the library and never deletes files. A share login can be changed (**Replace login**) or removed (**Delete login**).

Passwords go to the system keychain. Without one, create a password vault under **Credential storage**; its password cannot be recovered, and it is asked again after a restart before a protected share can be reached.

## Browse and search

The top bar holds **Home**, **Films**, **Series**, **Music**, **Podcasts**, **My list**, **Downloads**, **Search**, your profile and **Settings**.

![Home screen: top bar, then a preview of the film The Quiet Atlas with its poster, year and summary.](images/home.png)

**Films** and **Series** have filters: **Sort**, **Genre**, **Year**, **Show** (all, unwatched, watched, in progress, downloaded) and **Source**. Enter opens a filter, the arrows pick a value. **Downloaded** keeps the titles with a finished copy of your profile.

![Films page with the filter buttons and a row of six posters, from The Quiet Atlas to Copper River.](images/films.png)

A title opens its page: **Play**, the list buttons, and for admins **Correct information**. Back returns to where you were.

![Page of the film The Glass Meadow: 2019, Adventure, source Home media, a summary, Play, "Information from TMDB", and buttons to add to the watchlist, favourites or a playlist, correct the information, or go back.](images/film-detail.png)

A series page lists its seasons and episodes. Moving onto a season shows its episodes; Enter on an episode plays it.

![Page of the series Paper Lantern with a Play episode 1 button, the Season 1 button and three episode cards.](images/series-detail.png)

**Search** finds films and series by title or file name, and music, as you type. With the on-screen keyboard open, Right from the last key of a row moves to the results.

![Search page: "orch" typed with the on-screen keyboard, and the film Silent Orchard listed beside it.](images/search.png)

## Correct recognition

A film or series recognised wrongly, or not at all, can be fixed by an admin: open its page, **Correct information**, and enter the admin PIN. With a TMDB key, search and choose the right match (for an episode, also the season and episode). With or without a key, **Edit information** sets the title, year, summary and age level. Corrections survive restarts and rescans.

![Correct information screen for the file Northern Signal (2017).mp4: a note that searching needs TMDB_API_KEY, then editable Title, Year and Summary fields.](images/correct-information.png)

## Watch

![Player of Copper River with a progress bar, the time 0:15 of 2:00, and the buttons for seeking, pause, audio and subtitles and Back. The video area is black because the capture display cannot show it.](images/player.png)

Press **T**, or choose **Audio and subtitles**, to change the audio track or the subtitles while playing. Audio-description tracks are labelled. **Subtitle appearance** changes size, colour, background and timing.

![Menu with the audio tracks English and French (audio description), subtitles Off or English, and the subtitle size, colour, background and timing choices.](images/audio-subtitle-menu.png)

**Progress.** A position is saved after the first 30 seconds. A video counts as watched at 95 %, or with less than 2 minutes left, so videos of about two minutes or less are never resumed. A title in progress offers **Resume from** or **Play from start** and appears under **Continue watching**.

![Page of Northern Signal with the buttons "Resume from 3:08" and "Play from start".](images/resume.png)

For a series, the next episode starts after a 10 second countdown with **Play now** and **Cancel**. Turn this off with **Play the next episode automatically** in Settings.

## Watchlist, favourites and playlists

**My list** has three parts. Add films and series to the watchlist or favourites from their page; music and podcasts from their lists (**Add to favourites**, **Add to a playlist**). In **Add to a playlist**, choose a playlist or type a new name, then **Add**. In a playlist you can reorder, remove, rename and delete. **Play music and podcasts** queues its audio entries; videos in it are started one by one. Entries that are unreachable or not allowed for the profile are marked.

![My list on the Watchlist part, showing Northern Signal with a Remove button.](images/my-list.png)

## Music and podcasts

**Music** groups audio files by album and artist, from the tags inside the files. A cover must be embedded in the file, or is fetched from the Cover Art Archive; image files beside the tracks are not read. Album years and missing covers can come from MusicBrainz and the Cover Art Archive (only album and artist names are sent; set `SALOKINO_MUSIC_ENRICHMENT=off` to send nothing).

Choosing a track plays its list from there. The player at the top of the page has Previous, Play or Pause, Next, 10 second steps, Stop, **Shuffle**, **Repeat** (off, all, one), **Lyrics**, and **Up next** with Up, Down and Remove. Lyrics come from a `.lrc` file with the same name as the track, or its tags; timed lyrics follow the song. The queue is emptied when you switch profile or quit, and music and podcast positions are not saved.

![Album Paper Weather with the track Morning Static playing, its controls, synthetic timed lyrics with the current line marked, and the Up next list.](images/now-playing.png)

**Podcasts.** An admin subscribes under **Settings**, **Podcasts**, with the address of an RSS feed, and can **Refresh** or **Remove** it (there is no automatic refresh). Listings work offline; playing an episode that is not downloaded needs the network.

![Page of the synthetic podcast Field Notes with three episodes, each with Add to queue, Download, Add to favourites and Add to a playlist.](images/podcast.png)

## Offline downloads

**Download** appears on a film, an episode or a track stored on an SMB share, and on podcast episodes (files already on this computer need none). **Downloads** shows progress and space used, with Cancel, Retry, Play and Remove. A completed copy plays without its source. An admin sets the folder and the storage limit (20 GB until changed) under **Settings**, **Downloads**, and can remove any copy.

![Downloads page: 1 MB of 20.0 GB used, and one episode marked Available offline with Play and Remove.](images/downloads.png)

## Parental controls

An admin makes a viewer a kids profile: **Settings**, **Profiles**, **Kids rules**. Choose the highest age level (all ages, 7+, 12+, 16+ or 18+), whether explicit music and podcasts are allowed, and a 4-digit parental PIN. Titles above the level **and unrated titles** are hidden and cannot be played, on the TV and from a phone. Leaving a kids profile asks for the parental PIN, plus the PIN of the profile you open, if it has one.

![Window Open Alex with two fields, Parental PIN and PIN, and the buttons Cancel, Forgot the PIN and Open.](images/leave-kids-profile.png)

## Themes, text size and motion

In **Settings**, each profile picks **Salokino Dark** (rows, top bar), **Salokino Light** (grid, side menu) or the installation default (chosen by an admin). **Text and motion** sets text size from 100 to 150 % and **Reduce motion**. Both apply at once. Screen reader announcements are built in; see the [accessibility notes](../architecture/accessibility.md) for what was checked and what was not.

![Home screen in the light theme: side menu, the sleep timer tile and the Continue watching row.](images/light-theme.png)

![Settings in the light theme at 150 % text size.](images/text-150.png)

## Extensions

Extensions add home tiles, content sources or series information. Under **Settings**, **Extensions**, an admin chooses **Install from a file** (a `.zip` package) or **Open a catalogue folder**, reads the permissions and accepts them or cancels. An extension can be configured, disabled, updated (a new permission is asked again) and uninstalled without restarting.

![Settings showing the installed Sleep timer extension, what it is allowed to do, and Disable and Uninstall buttons.](images/settings-extensions.png)

* **Sleep timer**: a home tile that stops playback after 15, 30, 60 or 90 minutes.
* **Internet Archive**: a short list of openly licensed films under **Extensions** on the home screen. Kids profiles cannot play them.
* **TVmaze**: summaries, cast and episode information on series pages, credited to TVmaze (CC BY-SA).

The packages are built from the repository with `pnpm extensions:package` (see the [extension guide](extension-development.md)). The last two were tested with recorded-style responses, not against the real services.

![Home screen with the Sleep timer tile offering to stop after 15, 30, 60 or 90 minutes.](images/sleep-timer.png)

## Pair a phone

The phone and the TV must be on the same network, and the desktop computer must accept connections on TCP port 8443.

1. On the TV: **Settings**, unlock the admin settings, **Phone remote**, **Pair a phone**. The window lasts five minutes.
2. On the phone, open **Salokino Remote**, choose your TV in **Choose a TV** and:
   * **Scan the QR code**; or
   * **Type the code instead**: compare every group of the fingerprint with the TV, confirm **They are identical**, then type the six digits.
3. The phone is now listed on the TV. **Revoke** removes it; **Forget this TV** on the phone removes the pairing there.

![Window on the TV with a QR code, the certificate fingerprint in groups of four and a six-digit code.](images/pair-phone.png)

## Use the phone remote

The buttons are named for TalkBack. Tabs:

* **Remote**: what is playing, 10 seconds back or forward, play or pause, stop, volume, arrows (hold to repeat), OK and Back, audio and subtitle choices.
* **Library**: browse and search, open a title, **Play on TV**, **Add to queue**, favourites and watchlist.
* **My list**: favourites, watchlist and playlists (playlists cannot be edited from the phone).
* **Queue**: move up or down, remove.
* **Send**: see below.

What the phone shows and may do follows the profile active on the TV. Choosing a profile and typing text on the TV are not possible from the phone, and while the admin settings are open on the TV, remote navigation is refused.

## Send a link or a song

On the **Send** tab, paste the address of a **video file or stream** (`http` or `https`) and **Play link on TV**; web pages such as YouTube do not work. **Choose a song to send** takes an MP3, Ogg or WAV file up to 100 MiB; the TV keeps it for up to 24 hours. Kids profiles cannot play shared media.
