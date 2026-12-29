# Changelog

## Unreleased

* A sleep timer extension adds a home tile that stops playback after 15, 30, 60 or 90 minutes ([#92](https://github.com/salokino-app/salokino/issues/92)).
* A TVmaze extension adds summaries, cast and episode information to series pages, with its CC BY-SA credit, without replacing what the library already records ([#91](https://github.com/salokino-app/salokino/issues/91)).
* An Internet Archive extension offers a short list of openly licensed films to browse and play under Extensions, once an admin installs it from its catalogue ([#90](https://github.com/salokino-app/salokino/issues/90)).
* Admins can install extensions from a package file or a catalogue folder under Settings, accept their permissions, configure, update, disable and uninstall them without restarting; extension tiles appear on the home screen ([#89](https://github.com/salokino-app/salokino/issues/89)).
* An admin can turn a viewer into a kids profile under Settings, with an age level and a parental PIN. Titles above the level and unrated titles are hidden and cannot be played, and leaving the profile needs the parental PIN ([#75](https://github.com/salokino-app/Salokino/issues/75)).
* Admins can change the installation default theme, used by profiles without their own choice ([#86](https://github.com/salokino-app/salokino/issues/86)).
* A text size up to 150 % and a reduced-motion setting per profile; selections and errors no longer rely on colour alone ([#93](https://github.com/salokino-app/salokino/issues/93)).
* Subtitle size, colour, background and timing can be changed during playback, and audio-description tracks are labelled ([#84](https://github.com/salokino-app/salokino/issues/84)).
* Two themes, chosen per profile in Settings and applied without a restart: Salokino Dark (rows, top bar) and Salokino Light (grid, side menu) ([#86](https://github.com/salokino-app/salokino/issues/86)).
* Profiles can be locked with a 4-digit PIN. Admins need it, and enter it again to reach the admin settings (sources, profiles, credential storage); a recovery code replaces a forgotten admin PIN ([#62](https://github.com/salokino-app/Salokino/issues/62)).
* Household members have their own profile, chosen on a "Who's watching?" screen at launch and from the top bar; progress, history and the autoplay choice are separate for each. Existing playback data moves to "Profile 1", which you can rename under Settings ([#61](https://github.com/salokino-app/Salokino/issues/61)).
* Passwords and other secrets are stored in the system keychain, or, when none is available, in a vault encrypted with a master password managed under Settings ([#50](https://github.com/salokino-app/Salokino/issues/50)).

## Maintaining release notes

* In the pull request that introduces a user-facing change, add a short entry under **Unreleased**. Describe what changed for users and link to the pull request or issue.
* When preparing a release, the release maintainer moves those entries into a new section directly below **Unreleased**, with the version and release date in `YYYY-MM-DD` format.
* The release maintainer uses that section as the notes for the corresponding GitHub release and leaves **Unreleased** ready for the next change.
