# Changelog

## Unreleased

* Fixed: the window showing a recovery code closes only with "I wrote it down"; Cancel and Back no longer dismiss it.
* Fixed: the "Downloaded" choice of the Films and Series filter now lists the titles saved by the profile.
* Fixed: the About text of the Android app no longer says that remote control is not available.
* A user guide and a troubleshooting page cover the desktop app and the Android remote ([#98](https://github.com/salokino-app/salokino/issues/98)).
* Fixed: on a system set to the C or POSIX locale, adding or rescanning a source did nothing.
* Fixed: an episode started by autoplay now lists its audio and subtitle tracks and loads its subtitle files.
* Browsing a large library uses less memory: poster tiles get smaller copies of the posters ([#94](https://github.com/salokino-app/salokino/issues/94)).
* A guide and a tutorial extension show how to write, package and install an extension ([#99](https://github.com/salokino-app/salokino/issues/99)).
* The installers include the licence of Salokino and the notices of its Rust and npm dependencies ([#102](https://github.com/salokino-app/salokino/issues/102)).
* Posters, album covers and extension artwork are shown in the desktop application: the content security policy blocked the channel that carries them, and made it slower ([#94](https://github.com/salokino-app/salokino/issues/94)).
* A sleep timer extension adds a home tile that stops playback after 15, 30, 60 or 90 minutes ([#92](https://github.com/salokino-app/salokino/issues/92)).
* A TVmaze extension adds summaries, cast and episode information to series pages, with its CC BY-SA credit, without replacing what the library already records ([#91](https://github.com/salokino-app/salokino/issues/91)).
* An Internet Archive extension offers a short list of openly licensed films to browse and play under Extensions, once an admin installs it from its catalogue ([#90](https://github.com/salokino-app/salokino/issues/90)).
* Admins can install extensions from a package file or a catalogue folder under Settings, accept their permissions, configure, update, disable and uninstall them without restarting; extension tiles appear on the home screen ([#89](https://github.com/salokino-app/salokino/issues/89)).
* Fixed: cancelling the next episode could leave its frozen prompt on screen, where Back no longer left the player.
* The Android app has a remote screen: arrows, OK and Back, play, pause, seek, volume, audio and subtitle selection, with the live state of the TV, haptics and TalkBack labels ([#55](https://github.com/salokino-app/Salokino/issues/55)).
* The Android remote pairs with the TV by scanning its QR code, or by comparing the certificate fingerprint and typing the code, and reconnects to it securely ([#53](https://github.com/salokino-app/Salokino/issues/53)).
* The Android remote lists the media centres on your network: they announce themselves with Avahi on Linux and DNS-SD on Windows ([#51](https://github.com/salokino-app/Salokino/issues/51)).
* A video link or a song can be sent from the Android remote to the TV. Songs are kept for up to 24 hours; kids profiles cannot play shared media ([#83](https://github.com/salokino-app/Salokino/issues/83)).
* The Android remote browses and searches the library, starts or queues titles, edits the queue, stops playback and shows My list, under the same parental rules as the TV ([#82](https://github.com/salokino-app/Salokino/issues/82)).
* A paired phone can stop playback, keeping the queue for the next Play, and follows changes of the queue ([#107](https://github.com/salokino-app/Salokino/issues/107), [#78](https://github.com/salokino-app/Salokino/issues/78)).
* A paired phone can navigate the media centre, play, pause, seek, set the volume and choose audio and subtitle tracks, and follows what is playing ([#54](https://github.com/salokino-app/Salokino/issues/54)).
* An admin can pair phones for remote control under Settings, with a QR code or a six-digit code, and revoke them; the media centre accepts their encrypted connections on port 8443 ([#52](https://github.com/salokino-app/Salokino/issues/52)).
* A film, episode or track of a share, or a podcast episode, can be downloaded and played without its source. Downloads shows progress and disk usage with cancel, retry and remove; an admin sets the folder and storage limit and can remove any copy ([#81](https://github.com/salokino-app/Salokino/issues/81)).
* A source that cannot be reached is marked offline, login refused or share not found, with a Retry button; the library stays browsable, and playback that loses its share stops cleanly and returns to the library ([#59](https://github.com/salokino-app/Salokino/issues/59)).
* SMB shares of a NAS, Windows computer or Samba server can be added as sources under Settings, typed in or picked from the servers found on the network, then scanned and played with seeking. The login is kept in the credential store ([#58](https://github.com/salokino-app/Salokino/issues/58)).
* An admin can subscribe to podcasts by RSS feed address under Settings; they can be browsed offline and played ([#80](https://github.com/salokino-app/Salokino/issues/80)).
* Lyrics from `.lrc` files and audio tags are shown with the playing track, following the song when they are timed ([#79](https://github.com/salokino-app/Salokino/issues/79)).
* Albums and tracks play, with a queue you can edit, next and previous, shuffle and repeat ([#78](https://github.com/salokino-app/Salokino/issues/78)).
* Music is organised by album and artist from the audio tags, with artwork, a filter and music matches in Search. Album years and missing covers can come from MusicBrainz and the Cover Art Archive ([#77](https://github.com/salokino-app/Salokino/issues/77)).
* An admin can correct a title from its page: search TMDB and choose the right match, or type the title, year, summary and age rating. Corrections are kept across restarts, rescans and metadata refreshes, and each page says where its information comes from ([#60](https://github.com/salokino-app/Salokino/issues/60)).
* Films and series can be saved to a watchlist from their page and found under My list, separately for each profile ([#103](https://github.com/salokino-app/Salokino/issues/103)).
* Each profile keeps favourites and playlists under My list, added from a film or series page and from music and podcasts; a playlist's music and podcasts play through the queue; playlist entries can be reordered, renamed lists and removed entries stay after restart, and entries that are unreachable or restricted are marked and cannot be started ([#76](https://github.com/salokino-app/Salokino/issues/76)).
* An admin can turn a viewer into a kids profile under Settings, with an age level and a parental PIN. Titles above the level and unrated titles are hidden and cannot be played, and leaving the profile needs the parental PIN ([#75](https://github.com/salokino-app/Salokino/issues/75)).
* Admins can change the installation default theme, used by profiles without their own choice ([#86](https://github.com/salokino-app/salokino/issues/86)).
* A text size up to 150 % and a reduced-motion setting per profile; selections and errors no longer rely on colour alone ([#93](https://github.com/salokino-app/salokino/issues/93)).
* Subtitle size, colour, background and timing can be changed during playback, and audio-description tracks are labelled ([#84](https://github.com/salokino-app/salokino/issues/84)).
* Two themes, chosen per profile in Settings and applied without a restart: Salokino Dark (rows, top bar) and Salokino Light (grid, side menu) ([#86](https://github.com/salokino-app/salokino/issues/86)).
* Profiles can be locked with a 4-digit PIN. Admins need it, and enter it again to reach the admin settings (sources, profiles, credential storage); a recovery code replaces a forgotten admin PIN ([#62](https://github.com/salokino-app/Salokino/issues/62)).
* Household members have their own profile, chosen on a "Who's watching?" screen at launch and from the top bar; progress, history and the autoplay choice are separate for each. Existing playback data moves to "Profile 1", which you can rename under Settings ([#61](https://github.com/salokino-app/Salokino/issues/61)).
* Passwords and other secrets are stored in the system keychain, or, when none is available, in a vault encrypted with a master password managed under Settings ([#50](https://github.com/salokino-app/Salokino/issues/50)).
* One Bash or PowerShell command installs the licensed demo library, with checksum verification. ([#49](https://github.com/salokino-app/Salokino/issues/49))
* Android remote: an About button explains what the app is for. ([#45](https://github.com/salokino-app/Salokino/issues/45))
* Version tags publish a GitHub release with the AppImage, the Windows installer and the signed Android APK. ([#26](https://github.com/salokino-app/Salokino/issues/26))

## Maintaining release notes

* In the pull request that introduces a user-facing change, add a short entry under **Unreleased**. Describe what changed for users and link to the pull request or issue.
* When preparing a release, the release maintainer moves those entries into a new section directly below **Unreleased**, with the version and release date in `YYYY-MM-DD` format.
* The release maintainer uses that section as the notes for the corresponding GitHub release and leaves **Unreleased** ready for the next change.
