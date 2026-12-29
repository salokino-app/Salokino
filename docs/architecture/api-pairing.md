# Pair a phone with a TV

A person at the TV opens a pairing window to authorize one phone. The phone prompts the user to scan the TV’s QR code to verify its certificate. If scanning is unavailable, the user can compare fingerprints and enter the on-screen code. The TV then verifies the phone's one-time proof and issues a device token. The same token authenticates HTTPS commands and the WSS event subscription. [Remote control API](api-reference.md) · [ADR-006](../adr/006-remote-control-transport.md)

```mermaid
sequenceDiagram
    actor User
    participant TV
    participant LAN as mDNS / DNS-SD
    participant Phone
    TV->>LAN: Advertise _salokino._tcp with SRV target and port
    Note over TV,LAN: TXT api=1 and host set to the installation's stable TLS name
    Phone->>LAN: Browse and resolve the selected TV
    LAN-->>Phone: Resolved address and port, TXT TLS name and API version
    User->>TV: Open a five-minute pairing window
    alt Default: scan the TV’s QR code
        TV-->>Phone: QR with certificate fingerprint and one-time secret
        Phone->>TV: Verify TLS certificate against QR pin and hostname
    else Manual fallback when scanning is unavailable
        Phone->>TV: Inspect candidate TLS certificate without credentials
        User->>Phone: Compare full fingerprints on both screens and confirm
        Phone->>TV: Verify TLS certificate against confirmed pin and hostname
        User->>Phone: Enter the six-digit TV code
    end
    Phone->>TV: POST /api/v1/pair over pinned HTTPS with one proof
    TV->>TV: Consume window and record device with token hash
    TV-->>Phone: 201 Created with device token
    Phone->>Phone: Store token with TV pin and TLS name using Keystore-backed storage
    opt Reconnect after disconnect
        Phone->>LAN: Resolve TV again
        Phone->>TV: Connect to resolved endpoint and verify saved TLS name and pin
        Phone->>TV: Open WSS /api/v1/events with bearer token
        TV-->>Phone: 101 Switching Protocols
        Phone->>TV: GET /api/v1/state with bearer token over HTTPS
    end
```

## Find and verify the TV

The desktop advertises `_salokino._tcp` on the LAN. Its DNS-SD TXT record has two required attributes. `api=1` identifies the API major version. `host` gives the installation's stable TLS hostname in ASCII without a trailing dot. On first setup, the TV generates a random installation ID and persists the name `salokino-<id>.local` with its certificate and key. DNS-SD supplies the current endpoint independently. For example, if a collision renames the SRV target to `salokino-2.local.`, the TV continues advertising the same TXT `host` and presenting the same certificate. Advertisements are public and unauthenticated. Keep fingerprints, proofs and tokens out of TXT records. [ADR-007](../adr/007-mdns-zeroconf.md) · [Product name](../project_decision/002-product-name-and-graphic-charter.md)

On Android, resolve the selected service with `NsdManager` and read `api` and `host` from the resolved service's `getAttributes()` map, available on API 24. Skip the candidate if the version is missing or unsupported, or if `host` is missing or invalid. Connect the socket directly to the IP address and port returned by service resolution. Use `host` as the HTTPS or WSS URL hostname, the TLS server name (SNI), and the name checked against the certificate. On reconnection, select a candidate matching the saved TLS name and verify its certificate against the saved pin before sending the token. This works even when Android returns only an IP address for the SRV target. [Android service discovery API](https://developer.android.com/reference/android/net/nsd/NsdServiceInfo#getAttributes())

The TV issues its persistent self-signed TLS certificate with a ten-year lifetime and its stable TLS hostname in the DNS subject alternative name. The pin is the SHA-256 digest of the DER-encoded leaf certificate, represented as 64 hexadecimal digits. The TV displays it in groups for comparison. The phone's native TLS verifier checks the hostname, validity dates and exact digest on every HTTPS and WSS connection. Trust is scoped to the paired TV. Replace the certificate on the TV before expiry and pair each phone again using the new fingerprint. If the certificate has already expired, the same replacement and pairing steps restore access. [ADR-006](../adr/006-remote-control-transport.md)

- **Scan the QR code (default).** The TV displays a QR code encoding a UTF-8 JSON object with `fingerprint_sha256` and `qr_secret` strings. The secret is 16 cryptographically random bytes encoded as unpadded base64url. The phone uses the scanned fingerprint to verify the selected endpoint before sending the secret.
- **Pair manually (fallback).** The phone reads the candidate certificate in a credential-free TLS probe and displays its fingerprint. The user compares the entire digest with the TV screen and confirms an exact match. The phone then opens a verified connection using that pin and accepts the code. A mismatch ends the attempt. The phone never submits a code on the probe connection.

For a curl client, export the public leaf certificate obtained from the TLS probe as PEM, compare its DER SHA-256 fingerprint with the TV display, and use that verified file with the TXT TLS name and the resolved endpoint. [API connection examples](api-reference.md#connect-a-paired-device)

## Exchange a proof for a token

Opening pairing on the TV creates one window with two independent proofs, the QR secret and a uniformly random six-digit decimal code (including leading zeros). Both expire five minutes after opening. Opening a new window invalidates the previous one. Only the local TV interface can open a window. The TV counts incorrect proofs across both methods and all clients, so anyone on the LAN can close the current window with five wrong guesses. The user can immediately open a fresh window on the TV.

`POST /api/v1/pair` accepts UTF-8 JSON over pinned HTTPS. Supply the device's display `name`, `platform` (`android`), and exactly one string proof. The manual and QR request bodies respectively look like these examples.

```json
{"name":"Pixel 8","platform":"android","code":"041782"}
```

```json
{"name":"Pixel 8","platform":"android","qr_secret":"aqscJy7hDb5hmsIy9LNv4A"}
```

The TV accepts the first valid proof, consumes both proofs and creates one `paired_device` record as one atomic operation. Concurrent submissions can produce at most one success. The token is 32 cryptographically random bytes encoded as unpadded base64url. The TV stores the hex SHA-256 of the token's ASCII representation with the device name, platform and pairing time. It returns the token once, after persistence succeeds, with `201 Created` and `Cache-Control: no-store`. [Device schema](data-model-users.md#paired_device)

```json
{"device_token":"A9bCdeFgHijkLmnPqRstUvWxYz0123456789abcdefg"}
```

The phone stores the token, verified TLS name and associated pin using Android Keystore-backed storage. Keep the token and pairing proofs out of URLs and logs. A token remains valid across ordinary reconnects and restarts until revoked. [ADR-008](../adr/008-credential-storage-and-cryptography.md)

## Use, revoke and replace a token

Before pairing, a phone can discover the service, inspect its public certificate and submit a pairing proof. Without a valid token, the TV refuses library reads, playback state, commands and the event subscription with `401 invalid_token` and `WWW-Authenticate: Bearer`. It checks authentication before serving data, performing an action or upgrading the socket.

The phone sends `Authorization: Bearer <device-token>` on every protected HTTPS request and WSS handshake after TLS verification. The TV hashes the presented token and checks for a matching device with an empty `revoked_at`. Authenticated media operations follow the active profile and parental controls. Administrative actions require separate authentication. [Users and permissions](users-and-permissions.md)

An authenticated admin selects the paired device on the TV and revokes it. The TV records `revoked_at`, refuses subsequent use of that token, stops event delivery and closes the device's open sockets with `1008`. To authorize the phone again, open a fresh window and repeat either pairing path. Success creates a new device record and token. The old record stays revoked. [Event connection behavior](api-reference.md#subscribe-to-tv-events)

## Failures and recovery

Pairing errors use the API's JSON error envelope. For example, an incorrect proof while attempts remain returns HTTP 403 with this body.

```json
{"error":{"code":"pairing_proof_incorrect","message":"Check the code or scan the TV again."}}
```

| Condition | TV behavior | Phone or user action |
| --- | --- | --- |
| Malformed JSON or invalid fields | Return `400 invalid_request` for malformed JSON or `422 invalid_argument` for invalid fields, including both or neither proof. | Correct the request. |
| Wrong code or QR secret | Return `403 pairing_proof_incorrect` for the first four incorrect proofs. On the fifth, close the window and return `409 pairing_closed`. | Check the TV display and retry while the window is open. Open a fresh window locally after lockout. |
| Expired, consumed or closed window | Return `409 pairing_closed`. A used code and QR secret cannot issue a second token. | Open a fresh window. If the first success response was lost, revoke the unused device entry on the TV and pair again. |
| Network, TV address or SRV target changes | Existing connections may drop. The TV advertises its current endpoint with the same TXT TLS name. | Rediscover on the reachable LAN. Verify the saved TLS name and pin before using the token, then reopen events and fetch a fresh state snapshot. |
| TV restarts | Pending windows close. On startup the TV loads its saved certificate, key and paired-device records and advertises again. | Rediscover and reconnect with the saved pin and token. If pairing was interrupted, start a new window. |
| Certificate changes or hostname verification fails | TLS verification ends the connection before an HTTP request or WSS handshake reaches the API. | Withhold all credentials. Check the selected TV. After an intentional certificate replacement, revoke the old device entry on the TV and pair afresh using its screen. |
| Token is invalid or revoked | Return `401 invalid_token` on requests and handshakes. Revocation closes active event sockets with `1008`. | Discard the unusable token and pending event state. Pair again with a fresh window. |

## Implementation notes (#52)

The desktop server is in `apps/desktop/src-tauri/src/remote`. Choices this contract leaves open:

- The certificate and its private key are kept in `remote-identity.json` in the application data folder, readable by the user only, so the TV can restart unattended. Deleting the file and restarting creates a new identity; every phone must then pair again.
- The server listens on port 8443, or on a free port when it is taken, on IPv4 and IPv6. A firewall must allow incoming TCP connections to it.
- Only an admin who has entered their PIN can open a pairing window or revoke a phone, under Settings. Closing the window on the TV invalidates its proofs.
- One address may make 20 pairing or unauthenticated requests per minute, then receives `429 too_many_attempts` with `Retry-After`. Request bodies are limited to 16 KiB, and a device to four event connections.

## Discovery prerequisites (#51)

- The phone and the TV are on the same local network, without client isolation (common on guest Wi-Fi) and without a router between them: mDNS is not routed.
- **Linux TV:** `avahi-daemon` installed and running. A firewall must allow UDP 5353 (mDNS) and TCP 8443, for example `sudo ufw allow 5353/udp && sudo ufw allow 8443/tcp`. Without Avahi the server still runs, but phones cannot find it.
- **Windows TV:** Windows 10 1903 or later. Allow the application on private networks in Windows Defender Firewall; mark the home network as private.
- **Android phone:** Android 7 or later, on Wi-Fi.

The TV appears as `<application> (<computer name>)`.

## Android app (#53)

The app keeps the token, the certificate fingerprint, the TLS name and the listed name of the TV in one Keystore-encrypted entry. Pinned HTTPS is done in Kotlin (`mobile/pairing`): the pinned certificate must be the one presented, within its dates and naming the TLS host, or nothing is sent. After a restart the app searches the network for the saved TLS name; a certificate that does not match the pin is reported without sending the token, and a revoked token is deleted.

## Remote screen (#55)

The app opens the event socket, reads `GET /state` and applies only events with a higher revision. `profile.changed` reads the snapshot again. A closed socket is reopened after 1, 2 and 5 seconds, then the TV is searched for again; returning from the background starts a fresh socket. Only held arrows repeat.
