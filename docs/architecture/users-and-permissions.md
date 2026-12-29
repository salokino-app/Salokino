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

Credential handling follows [ADR-008](../adr/008-credential-storage-and-cryptography.md). Admin sessions must end on logout or account switch. First-admin setup, authentication details, session expiry and recovery remain to be specified.
