# Changelog

## Unreleased

* Passwords and other secrets are stored in the system keychain, or, when none is available, in a vault encrypted with a master password managed under Settings ([#50](https://github.com/salokino-app/Salokino/issues/50)).

## Maintaining release notes

* In the pull request that introduces a user-facing change, add a short entry under **Unreleased**. Describe what changed for users and link to the pull request or issue.
* When preparing a release, the release maintainer moves those entries into a new section directly below **Unreleased**, with the version and release date in `YYYY-MM-DD` format.
* The release maintainer uses that section as the notes for the corresponding GitHub release and leaves **Unreleased** ready for the next change.
