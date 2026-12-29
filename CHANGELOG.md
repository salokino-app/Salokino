# Changelog

## Unreleased

* Podcasts can be subscribed to by RSS feed address, browsed offline and played ([#80](https://github.com/salokino-app/Salokino/issues/80)).
* Lyrics from `.lrc` files and audio tags are shown with the playing track, following the song when they are timed ([#79](https://github.com/salokino-app/Salokino/issues/79)).
* Albums and tracks play, with a queue you can edit, next and previous, shuffle and repeat ([#78](https://github.com/salokino-app/Salokino/issues/78)).
* Music is organised by album and artist from the audio tags, with artwork, a filter and music matches in Search. Album years and missing covers can come from MusicBrainz and the Cover Art Archive ([#77](https://github.com/salokino-app/Salokino/issues/77)).
* Household members have their own profile, chosen on a "Who's watching?" screen at launch and from the top bar; progress, history and the autoplay choice are separate for each. Existing playback data moves to "Profile 1", which you can rename under Settings ([#61](https://github.com/salokino-app/Salokino/issues/61)).
* Passwords and other secrets are stored in the system keychain, or, when none is available, in a vault encrypted with a master password managed under Settings ([#50](https://github.com/salokino-app/Salokino/issues/50)).

## Maintaining release notes

* In the pull request that introduces a user-facing change, add a short entry under **Unreleased**. Describe what changed for users and link to the pull request or issue.
* When preparing a release, the release maintainer moves those entries into a new section directly below **Unreleased**, with the version and release date in `YYYY-MM-DD` format.
* The release maintainer uses that section as the notes for the corresponding GitHub release and leaves **Unreleased** ready for the next change.
