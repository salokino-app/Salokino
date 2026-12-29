# Changelog

## Unreleased

* A source that cannot be reached is marked offline, login refused or share not found, with a Retry button; the library stays browsable, and playback that loses its share stops cleanly and returns to the library ([#59](https://github.com/salokino-app/Salokino/issues/59)).
* SMB shares of a NAS, Windows computer or Samba server can be added as sources under Settings, typed in or picked from the servers found on the network, then scanned and played with seeking. The login is kept in the credential store ([#58](https://github.com/salokino-app/Salokino/issues/58)).
* Profiles can be locked with a 4-digit PIN. Admins need it, and enter it again to reach the admin settings (sources, profiles, credential storage); a recovery code replaces a forgotten admin PIN ([#62](https://github.com/salokino-app/Salokino/issues/62)).
* Household members have their own profile, chosen on a "Who's watching?" screen at launch and from the top bar; progress, history and the autoplay choice are separate for each. Existing playback data moves to "Profile 1", which you can rename under Settings ([#61](https://github.com/salokino-app/Salokino/issues/61)).
* Passwords and other secrets are stored in the system keychain, or, when none is available, in a vault encrypted with a master password managed under Settings ([#50](https://github.com/salokino-app/Salokino/issues/50)).

## Maintaining release notes

* In the pull request that introduces a user-facing change, add a short entry under **Unreleased**. Describe what changed for users and link to the pull request or issue.
* When preparing a release, the release maintainer moves those entries into a new section directly below **Unreleased**, with the version and release date in `YYYY-MM-DD` format.
* The release maintainer uses that section as the notes for the corresponding GitHub release and leaves **Unreleased** ready for the next change.
