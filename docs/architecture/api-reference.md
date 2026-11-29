# Remote control API reference

This v1 contract is for developers building the phone remote and the media center. A paired phone sends commands over HTTPS and receives state changes over an authenticated WebSocket (WSS). Both use the LAN host and port advertised by the TV and the path prefix `/api/v1`. [Remote-control transport](../adr/006-remote-control-transport.md) · [LAN discovery](../adr/007-mdns-zeroconf.md)

## Connect a paired device

For the curl examples, use the DNS name covered by the TV certificate, the advertised port, a PEM copy of the TV's self-signed certificate whose fingerprint you verified during pairing, and the token issued to the device. Send `Authorization: Bearer <device-token>` on each HTTPS request and on the initial WSS upgrade request. The token identifies the device. Rust applies the TV's active profile, permissions, and parental controls to each command. [Pairing flow](flows.md#pair-a-phone) · [Users and permissions](users-and-permissions.md)

Run this setup once per Bash terminal. Replace the sample address, port, and certificate path with the values for your TV. Enter the token at the hidden prompt.

```bash
TV_ADDRESS='salokino.local:8443'
TV_CERT="$HOME/certs/salokino-tv.pem"
API_URL="https://$TV_ADDRESS/api/v1"
WSS_URL="wss://$TV_ADDRESS/api/v1"
read -r -s -p 'Paired device token: ' DEVICE_TOKEN
printf '\n'

tv_curl() {
  curl --silent --show-error --cacert "$TV_CERT" \
    --header "Authorization: Bearer $DEVICE_TOKEN" "$@"
}
```

Use `tv_curl --include` in place of `tv_curl` in an HTTPS example to see its status line and headers alongside the response body.

## Shared conventions

- Paths in the reference are relative to `/api/v1`. JSON requests and responses use `application/json` and UTF-8. The song upload uses multipart form data and returns JSON. An empty body contains zero bytes.
- JSON field names use `snake_case`. Treat IDs as opaque strings and reuse the values the TV returns. A media ID identifies a library item. A queue entry ID identifies one occurrence of that item in the queue.
- Playback positions and durations use integer milliseconds from the start of the media. Fields carrying these values end in `_ms`. Volume is an integer percentage from 0 (silent) to 100 (full volume).

## Error responses

When the API rejects an HTTPS request or a WSS handshake, it returns an HTTP error status and a JSON body with two required strings. Clients branch on the stable `error.code`. The human-readable `error.message` can change. Messages omit device tokens, PINs, and source credentials.

| HTTP status | `error.code` | When the client receives it |
| --- | --- | --- |
| 400 Bad Request | `invalid_request` | The server cannot parse the request body. |
| 401 Unauthorized | `invalid_token` | The device token is missing, invalid, or revoked. The response includes `WWW-Authenticate: Bearer`. |
| 403 Forbidden | `profile_restricted` | The device is paired, but profile permissions or a profile lock prevent the action. |
| 404 Not Found | `not_found` | The requested path or resource does not exist. |
| 405 Method Not Allowed | `method_not_allowed` | The path exists but does not accept this method. The `Allow` header lists accepted methods. |
| 409 Conflict | `invalid_state` | The command requires a different playback, queue, or input state. |
| 413 Content Too Large | `upload_too_large` | The song exceeds the server's upload limit. |
| 415 Unsupported Media Type | `unsupported_media_type` | The request uses an unsupported content type or audio file format. |
| 422 Unprocessable Content | `invalid_argument` | The body parses, but a required field is missing or a value is invalid. |
| 500 Internal Server Error | `internal_error` | An unexpected server failure prevented completion. |
| 503 Service Unavailable | `source_unavailable` | The media source is temporarily unreachable. |

**401 · Revoked device token** — Pair the device again.

```json
{"error":{"code":"invalid_token","message":"Pair this device again to control the TV."}}
```

**403 · Profile restriction** — The current profile cannot play the requested item.

```json
{"error":{"code":"profile_restricted","message":"Playback is restricted for the active profile."}}
```

**409 · Playback state conflict** — A paired device requested a seek while the player was idle.

```json
{"error":{"code":"invalid_state","message":"Load media before seeking."}}
```
