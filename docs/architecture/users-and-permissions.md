# Users and permissions

[<-- Overview](overview.md)

Accounts are local to one desktop installation. Each account has a profile and an `admin` or `viewer` role. Central accounts shared across installations are outside this design.

## Permissions

| Action                                                                     | Viewer | Admin |
| -------------------------------------------------------------------------- | ------ | ----- |
| Browse and play allowed media                                              | Yes    | Yes   |
| Manage own watchlist, favourites, playlists and progress                   | Yes    | Yes   |
| Download allowed media and manage own downloads                            | Yes    | Yes   |
| Use installed extensions within granted permissions                        | Yes    | Yes   |
| Create, disable or change accounts and roles                               | No     | Yes   |
| Install, update, enable, disable or remove extensions; change their grants | No     | Yes   |
| Manage sources, scans, parental rules and application settings             | No     | Yes   |
| Set download folder/limits or remove any user's download                   | No     | Yes   |

## Enforcement

- **Rust** checks the authenticated account and its current permissions for every operation; it never trusts a role supplied by a client.
- **SQLite** stores accounts, roles and profile-owned data. Personal data access is limited to the acting account ([ADR-004](../adr/004-local-persistence.md)).
- **React** displays permitted controls; hiding a button does not replace the Rust check.
- **Phones** follow the TV's active profile for media control. Selecting a profile or pairing a phone does not create an admin session; admin actions require explicit authentication in Rust.
- **Extensions** must satisfy both their granted capabilities and the acting user's permissions. Background calls cannot inherit admin privileges from installation ([ADR-018](../adr/018-extension-system-design.md)). The [host API](extension-api.md#acting-profile-and-background-calls) maps each operation to these rules.
- **Age restrictions** remain separate from roles. An adult viewer is not an admin; account switching must enforce profile locks and child-mode restrictions.
- **Offline copies** retain the same access restrictions as their library items ([Architecture > Downloads](offline-downloads.md)).

Credential handling follows [ADR-008](../adr/008-credential-storage-and-cryptography.md). Admin sessions must end on logout or account switch.

## Admin authentication

Status: **Proposed, to be confirmed by the team** ([#62](https://github.com/salokino-app/Salokino/issues/62)).

### Secret

An admin authenticates with the 4-digit PIN of their profile (`lock_pin_hash`), the same PIN that opens it, as drawn in the [wireframes](../design/wireframes.html). No separate password: it could not be typed comfortably with a remote. Four digits resist someone sitting at the TV only through the wrong-try limit; they do not protect against someone who can copy the database.

- Every profile may set or remove its own PIN; changing it needs the current one.
- An admin profile always has a PIN. Another admin can set it, or that of any profile.
- After 5 consecutive wrong tries, that profile's PIN is blocked for 60 s, whether it was typed to open the profile or to sign in ([API reference](api-reference.md#select-the-tv-profile)). The counter is kept in memory and restarts with the application.

### First admin

On the first launch, the only possible action is creating the first profile, which is the admin and needs a PIN. An admin profile that has none, such as `Profile 1` made from earlier playback data, can sign in only after setting one; until then anyone who opens that profile can set it.

### Sessions

- Opening a profile does not sign in: admin sections ask the PIN again, once per visit of Settings.
- A session belongs to one client (the TV, or later one phone) and to the active profile.
- It ends on leaving Settings, on a profile switch, when the profile is demoted, disabled, deleted or gets a new PIN, when the application quits, and after 10 minutes without an admin operation.

### Recovery of a forgotten PIN

- When an admin sets their own PIN (the first launch included), a 16-character recovery code is shown once. Only its Argon2id hash is stored. The window showing it closes only with "I wrote it down": Back and Escape leave it open.
- On the PIN screen of an admin profile, the code allows choosing a new PIN. It is used up and replaced by a new one. Wrong codes are limited like wrong PINs.
- Another admin can set the PIN without the code.
- A single admin who loses both the PIN and the code cannot recover them in the application; deleting `library.db` starts over, without the library, progress or history.

### Operations checked

Rust has one authorization entry point, `Auth::authorize(connection, client, active profile, permission)`. It succeeds only with a live session of an enabled admin who is the active profile. It guards profile management, sources and scans, source credentials, and creating, locking or deleting the credential vault. Unlocking the vault needs its master password only.

Parental rules need an admin session. The parental PIN only leaves the child profile ([implemented parental control](data-model-users.md#implemented-parental-control-75)).
