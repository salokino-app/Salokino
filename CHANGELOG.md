# Changelog

## Unreleased

* The Android app has a remote screen: arrows, OK and Back, play, pause, seek, volume, audio and subtitle selection, with the live state of the TV, haptics and TalkBack labels ([#55](https://github.com/salokino-app/Salokino/issues/55)).
* The Android remote pairs with the TV by scanning its QR code, or by comparing the certificate fingerprint and typing the code, and reconnects to it securely ([#53](https://github.com/salokino-app/Salokino/issues/53)).
* The Android remote lists the media centres on your network: they announce themselves with Avahi on Linux and DNS-SD on Windows ([#51](https://github.com/salokino-app/Salokino/issues/51)).
* Fixed: cancelling the next episode could leave its frozen prompt on screen, where Back no longer left the player.
* A paired phone can navigate the media centre, play, pause, seek, set the volume and choose audio and subtitle tracks, and follows what is playing ([#54](https://github.com/salokino-app/Salokino/issues/54)).
* An admin can pair phones for remote control under Settings, with a QR code or a six-digit code, and revoke them; the media centre accepts their encrypted connections on port 8443 ([#52](https://github.com/salokino-app/Salokino/issues/52)).
* Profiles can be locked with a 4-digit PIN. Admins need it, and enter it again to reach the admin settings (sources, profiles, credential storage); a recovery code replaces a forgotten admin PIN ([#62](https://github.com/salokino-app/Salokino/issues/62)).
* Household members have their own profile, chosen on a "Who's watching?" screen at launch and from the top bar; progress, history and the autoplay choice are separate for each. Existing playback data moves to "Profile 1", which you can rename under Settings ([#61](https://github.com/salokino-app/Salokino/issues/61)).
* Passwords and other secrets are stored in the system keychain, or, when none is available, in a vault encrypted with a master password managed under Settings ([#50](https://github.com/salokino-app/Salokino/issues/50)).

## Maintaining release notes

* In the pull request that introduces a user-facing change, add a short entry under **Unreleased**. Describe what changed for users and link to the pull request or issue.
* When preparing a release, the release maintainer moves those entries into a new section directly below **Unreleased**, with the version and release date in `YYYY-MM-DD` format.
* The release maintainer uses that section as the notes for the corresponding GitHub release and leaves **Unreleased** ready for the next change.
