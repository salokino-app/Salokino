# ADR-017: Profiles, playback resume and parental control

**Status:** Accepted

## Context

The media center must support several users, each with a history, favorites and progress, plus a child profile with parental control (classification and code) (§02-B/D, pp. 3-4). Three points are not defined: which profile the phone controls, what "resume synchronized by profile" means, and where the classification comes from.

## Technology choices

Profile selection model:

* A. "Netflix-like" picker on the media center: a "who's watching?" screen at launch and on demand; the profile is chosen with the remote or the mouse (the mouse stays optional); a profile can be locked with a PIN; the phone follows the active profile.
  * Pros: familiar and simple; one source of truth.
  * Cons: the phone cannot act as a different profile than the TV.
* B. Profile chosen on the phone when pairing.
  * Pros: phone-driven.
  * Cons: two sources of truth; harder to reason about the state of the TV.

Classification source:

* A. TMDB certifications for films and series, reduced to a few age levels (all audiences, 7+, 12+, 16+, 18+); the "explicit" flag for music and podcasts (audio tags, `itunes:explicit` in RSS feeds).
* B. Manual rating of every item only: too much work.

## Decision

**Selection: A.**

**Classification: A.**

* Progress is stored per profile in the media center database (ADR-004) and read by the TV and the phone through the API.
* It is used to resume a movie or an episode at the right moment, to propose the next episode of a series, to fill a "continue watching" row on the home screen and to chain the next episode automatically (§02-D, p. 4).
* Unrated content is hidden for a child profile; an adult can correct a rating by hand.
* The PIN is hashed with Argon2id (ADR-008). It is used to leave the child profile, to change parental settings and to open a PIN-locked profile.
* Proposed, to be confirmed by the team (#62): an admin's profile PIN also authenticates admin actions, for a session limited as described in [Users and permissions](../architecture/users-and-permissions.md#admin-authentication). The accounts and roles of that document are the profiles of this decision (#13).

## Consequences

* Unrated titles are hidden from children until an admin rates them.
* The PIN session and profile checks are enforced in Rust, so each new command or route must call them.
* The admin PIN session rules of the decision remain to be confirmed by the team.

## Notes

* Everything must stay possible with the arrow keys, Enter and Back (§02-B).
* Synchronization between several media centers is a bonus of the brief and out of scope.
