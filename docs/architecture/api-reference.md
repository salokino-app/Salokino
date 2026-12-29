# Remote control API reference

A paired phone sends HTTPS commands and receives WebSocket events (WSS) over the TV’s resolved LAN address and port. Both use `/api/v1`. [Remote-control transport](../adr/006-remote-control-transport.md) · [LAN discovery](../adr/007-mdns-zeroconf.md)

## Connect a paired device

To obtain a device token, verify the TV’s certificate fingerprint using its screen, then send `POST /pair` over pinned HTTPS without a bearer token. The JSON body contains the device’s display `name`, `platform` (`"android"`), and exactly one string proof, either `code` or `qr_secret`. On success the TV consumes the pairing window and returns `201 Created` with a `device_token` string in the JSON body and `Cache-Control: no-store`. [Pairing request and response examples](api-pairing.md#exchange-a-proof-for-a-token)

The curl examples require a PEM copy of the verified TV certificate, its TLS hostname from the DNS-SD TXT `host` attribute, and the selected service’s resolved IP address and port. In each Bash terminal, set these values and the certificate path for your TV, then enter the token at the hidden prompt. If discovery returns a new endpoint, update the IP address and port and run the setup again. Send the device token as `Authorization: Bearer <device-token>` on HTTPS requests and the WSS handshake. The TV enforces the active profile’s permissions and parental controls. [Users and permissions](users-and-permissions.md)

```bash
TV_HOST='salokino-42ca71de.local'
TV_IP='192.0.2.10' # Enclose IPv6 addresses in brackets.
TV_PORT=8443
TV_CERT="$HOME/certs/salokino-tv.pem"
API_URL="https://$TV_HOST:$TV_PORT/api/v1"
WSS_URL="wss://$TV_HOST:$TV_PORT/api/v1"
read -r -s -p 'Paired device token: ' DEVICE_TOKEN
printf '\n'

tv_curl() {
  curl --silent --show-error --cacert "$TV_CERT" \
    --resolve "$TV_HOST:$TV_PORT:$TV_IP" \
    --header @<(printf 'Authorization: Bearer %s\n' "$DEVICE_TOKEN") "$@"
}
```

The examples use curl 7.82 or later for `--json`. Add `--include` to see HTTP status and headers. To try the API end to end, follow the [quick start](#quick-start-from-library-to-playback).

## Shared conventions

- Paths in the reference are relative to `/api/v1`. JSON requests and responses use `application/json` and UTF-8. The song upload uses multipart form data and returns JSON. An empty body contains zero bytes.
- JSON field names use `snake_case`. The TV serializes integer database keys for media, profiles, and sources as decimal JSON strings (for example, key 42 becomes `"42"`). The pair `media_kind` and `media_id` identifies a library item. Queue entry IDs identify individual occurrences in the queue. Audio and subtitle track IDs are scoped to the current media. Clients treat all IDs as opaque and reuse the strings the TV returns.
- Playback positions and durations use integer milliseconds from the start of the media. Fields carrying these values end in `_ms`. Volume is an integer percentage from 0 (silent) to 100 (full volume).

## Error responses

HTTPS requests and WSS handshakes use the same JSON error body. Branch on `error.code` (stable string). Display `error.message` (human-readable string). Messages omit credentials.

| HTTP status | `error.code` | When the client receives it |
| --- | --- | --- |
| 400 Bad Request | `invalid_request` | The server cannot parse the request body. |
| 401 Unauthorized | `invalid_token` | The device token is missing, invalid, or revoked. The response includes `WWW-Authenticate: Bearer`. |
| 403 Forbidden | `profile_restricted` | The active profile’s permissions or parental controls forbid the action. |
| 403 Forbidden | `pin_required` | A profile switch requires the PIN named in `error.field` (`exit_pin` or `entry_pin`), and the request omitted it. |
| 403 Forbidden | `pin_incorrect` | The supplied PIN for `error.field` is incorrect and attempts remain. |
| 403 Forbidden | `pairing_proof_incorrect` | The pairing code or QR secret is incorrect and the window still has attempts remaining. |
| 404 Not Found | `not_found` | The requested path or resource does not exist. |
| 405 Method Not Allowed | `method_not_allowed` | The path exists but does not accept this method. The `Allow` header lists accepted methods. |
| 409 Conflict | `invalid_state` | The command requires a different playback, queue, or input state. |
| 409 Conflict | `pairing_closed` | The fifth incorrect proof closes the window, or there is no open window when the request arrives. |
| 413 Content Too Large | `upload_too_large` | The song exceeds the server's upload limit. |
| 415 Unsupported Media Type | `unsupported_media_type` | The request uses an unsupported content type or audio file format. |
| 422 Unprocessable Content | `invalid_argument` | The body parses, but a required field is missing or a value is invalid. |
| 429 Too Many Requests | `too_many_attempts` | The PIN named in `error.field` is in cooldown. `Retry-After` gives the remaining time in seconds. |
| 500 Internal Server Error | `internal_error` | An unexpected server failure prevented completion. |
| 503 Service Unavailable | `source_unavailable` | The media source is temporarily unreachable. |

Example response bodies:

| HTTP status | JSON body |
| --- | --- |
| 401 | `{"error":{"code":"invalid_token","message":"Pair this device again to control the TV."}}` |
| 403 | `{"error":{"code":"profile_restricted","message":"Playback is restricted for the active profile."}}` |
| 403 | `{"error":{"code":"pin_required","field":"exit_pin","message":"Enter the PIN to leave this profile."}}` |
| 403 | `{"error":{"code":"pin_incorrect","field":"entry_pin","message":"Incorrect PIN for the selected profile."}}` |
| 409 | `{"error":{"code":"invalid_state","message":"Load media before seeking."}}` |
| 429 | `{"error":{"code":"too_many_attempts","field":"entry_pin","message":"Wait before trying this PIN again."}}` |

## Navigation

`POST /navigation` sends one key press to the TV's focused screen. The request is a JSON object with one `key` string. Arrows move focus, Enter activates the focused control, and Back invokes the current screen's back action. The TV returns `204 No Content` with an empty body after handling the key, including when focus is already at the edge. [Focus and text input](../adr/019-screen-reader-and-text-input.md)

Run one line per key press.

```bash
tv_curl --json '{"key":"up"}'    "$API_URL/navigation"
tv_curl --json '{"key":"down"}'  "$API_URL/navigation"
tv_curl --json '{"key":"left"}'  "$API_URL/navigation"
tv_curl --json '{"key":"right"}' "$API_URL/navigation"
tv_curl --json '{"key":"enter"}' "$API_URL/navigation"
tv_curl --json '{"key":"back"}'  "$API_URL/navigation"
```

## Playback and volume

| Method and path | Request body | Example success response |
| --- | --- | --- |
| `POST /playback/play` | Empty | `200 OK` · `{"state":"playing"}` |
| `POST /playback/pause` | Empty | `200 OK` · `{"state":"paused"}` |
| `POST /playback/stop` | Empty | `200 OK` · `{"state":"idle"}` |
| `PUT /playback/position` | `{"position_ms":30000}` | `200 OK` · `{"position_ms":30000}` |
| `PUT /volume` | `{"volume":35}` | `200 OK` · `{"volume":35}` |

Pause keeps the current position. Play on a paused item continues from that exact position. Repeating either command after it succeeds returns the same state. Play with an empty queue and no current item, or pause with no current item, returns `409 invalid_state`.

When the player is idle, Play starts the first queue entry using the active profile’s saved progress for that library item. An `in_progress` item starts 5,000 ms before its saved position. A finished item or one with no saved progress starts at 0. Progress under 30,000 ms is discarded, so it supplies no resume position for a later session. [Saving progress and resume position](data-model-users.md#saving-progress-and-resume-position)

Stop unloads the playing or paused item and saves a video's progress for the active profile under the [resume rules](data-model-users.md#saving-progress-and-resume-position). Upcoming queue entries keep their order and wait for Play. Stop while idle returns the same response. Phones receive the `idle` state with empty media, progress and tracks, as `GET /state` then reports them.

Seek sets an absolute position and preserves the playing or paused state. The response reports the position the player reached. An idle player or a non-seekable stream returns `409 invalid_state`. A negative or fractional position, or a position beyond a known duration, returns `422 invalid_argument`. Volume can be set while idle. Fractional values or values outside 0–100 return `422 invalid_argument`.

```bash
tv_curl -X POST "$API_URL/playback/play"
tv_curl -X POST "$API_URL/playback/pause"
tv_curl -X POST "$API_URL/playback/stop"
tv_curl -X PUT --json '{"position_ms":30000}' "$API_URL/playback/position"
tv_curl -X PUT --json '{"volume":35}' "$API_URL/volume"
```

### Audio and subtitle tracks

Call `GET /playback/tracks` with an empty request body to read the current media’s track state. The same object appears in `GET /state` as `tracks` and in each `playback.tracks` event as `data`. Its `status` tells the phone when it can offer track selection.

| `status` | Track lists and selections |
| --- | --- |
| `idle` | No current media. Both lists are empty and both selected IDs are `null`. The snapshot and unload event use this state. A direct `GET /playback/tracks` returns `409 invalid_state`. |
| `loading` | The TV is discovering tracks. The GET returns `200 OK` with empty lists and `null` selections. Wait for the ready event before offering a choice. |
| `ready` | Discovery is complete. Each list contains the available tracks of that kind and can be empty. Each selected ID identifies a track in its list or is `null` when none is active. |

```bash
tv_curl "$API_URL/playback/tracks"
```

Example `200 OK` response for media with English audio and optional French subtitles:

```json
{
  "status": "ready",
  "audio_tracks": [{"id":"aud_1","label":"English"}],
  "subtitle_tracks": [{"id":"sub_1","label":"Français"}],
  "audio_track_id": "aud_1",
  "subtitle_track_id": null
}
```

| Method and path | Request body | Example success response |
| --- | --- | --- |
| `PUT /playback/audio-track` | `{"track_id":"aud_1"}` | `200 OK` · `{"track_id":"aud_1"}` |
| `PUT /playback/subtitle-track` | `{"track_id":"sub_1"}` | `200 OK` · `{"track_id":"sub_1"}` |
| `PUT /playback/subtitle-track` (disable) | `{"track_id":null}` | `200 OK` · `{"track_id":null}` |

Replace the example IDs with IDs from the corresponding list. Both selection commands return `409 invalid_state` while idle or loading. Once ready, a string ID absent from the requested list returns `404 not_found`. Only the subtitle selector accepts `null`.

```bash
tv_curl -X PUT --json '{"track_id":"aud_1"}' "$API_URL/playback/audio-track"
tv_curl -X PUT --json '{"track_id":"sub_1"}' "$API_URL/playback/subtitle-track"
tv_curl -X PUT --json '{"track_id":null}' "$API_URL/playback/subtitle-track"
```

## Phone text input

Focus an editable search field on the TV, then send `POST /input/text` with a JSON `text` string. The TV inserts the string at the caret, replacing any selected text. The field stays focused so the user can continue typing. Use the Enter navigation command to submit.

```bash
tv_curl --json '{"text":"Twinkle Twinkle"}' "$API_URL/input/text"
```

Success returns `204 No Content` with an empty body. If focus has moved to a button, read-only field, PIN field, or password field by the time the TV handles the request, it inserts nothing and returns `409 Conflict`. PINs and passwords go through their dedicated commands. [Interface rules](interfaces.md#shared-rules)

```json
{"error":{"code":"invalid_state","message":"Focus an editable text field on the TV."}}
```

## Browse the library

`GET /library/items` takes an empty request body and lists playable items visible to the TV's active profile. Use the optional `media_kind` query parameter to browse films (`film`), episodes (`episode`), music (`track`), or podcast episodes (`podcast_episode`). Omit it to browse all four. Each result carries the media reference to use in queue commands. [Media references and profile filtering](data-model-users.md#conventions)

Each item includes `saved_progress` for the active profile. Its value is `null` if that profile has no saved progress for the item. Otherwise it contains the saved `status` (`in_progress` or `finished`), `position_ms`, and `duration_ms` (`null` if unknown).

Browsing returns a flat list without hierarchy. `q` keeps the items whose title or subtitle contains every word, ignoring case. Each item also has a `subtitle` (artist and album, or podcast; empty for a video) and `available`, which is `false` while its file or source cannot be reached. Every list response names the `active_profile_id` it was built for: discard a response for another profile. Results are ordered by title with the media reference as a tie-breaker. `limit` defaults to 50 (range 1–100) and `offset` defaults to 0 (a nonnegative integer). Pass the returned `next_offset` with the same filter for the next page. The last page has `next_offset: null`. An empty page has `items: []`. An unknown kind or invalid pagination value returns `422 invalid_argument`.

```bash
tv_curl "$API_URL/library/items?media_kind=track&q=twinkle&limit=10&offset=0"
```

Example `200 OK` for a profile with one visible track (only videos keep a position today):

```json
{
  "active_profile_id": "2",
  "items": [
    {
      "media_kind": "track",
      "media_id": "42",
      "title": "Twinkle Twinkle Little Star",
      "subtitle": "Mozart · Nursery songs",
      "available": true,
      "saved_progress": null
    }
  ],
  "next_offset": null
}
```

A video with `"status":"in_progress"` at 45,000 ms resumes at 40,000 ms for this profile.

`GET /library/items/{media_kind}/{media_id}` returns one item with `year`, `summary`, `duration_ms` (each `null` if unknown), `favourite` and `watchlisted`. An unknown reference returns `404 not_found`; a restricted one returns `403 profile_restricted`.

```bash
tv_curl "$API_URL/library/items/track/42"
```

## Manage the queue

The TV’s playback queue lists upcoming entries in playback order. Starting an entry removes it from the queue. Editing the queue leaves the current item playing.

**Append an item.** Send the `media_kind` and `media_id` returned by the library to `POST /queue/entries`. Each POST adds one occurrence and returns `201 Created` with its new entry ID. Use Play to start playback. Unknown media returns `404 not_found`. A profile restriction returns `403 profile_restricted`. An item whose file or source cannot be reached returns `503 source_unavailable`. A full queue returns `409 invalid_state`.

`POST /playback/start` takes the same body and plays the item at once, replacing current playback and keeping the upcoming queue. It returns `200 OK` with `{"state":"playing"}` and the same errors.

```bash
tv_curl --json '{"media_kind":"track","media_id":"42"}' "$API_URL/playback/start"
```

```bash
tv_curl --json '{"media_kind":"track","media_id":"42"}' "$API_URL/queue/entries"
```

```json
{"entry_id":"entry_7","media_kind":"track","media_id":"42"}
```

**Inspect the queue.** Call `GET /queue` with an empty body. To try reordering, append the same track a second time. Starting from an empty queue, the response then looks like this. Substitute your TV's entry IDs in the remaining commands.

```bash
tv_curl "$API_URL/queue"
```

`200 OK`:

```json
{
  "entries": [
    {"entry_id":"entry_7","media_kind":"track","media_id":"42"},
    {"entry_id":"entry_8","media_kind":"track","media_id":"42"}
  ]
}
```

Each entry of `GET /queue` also has its `title`; `queue.changed` and the snapshot carry the references only.

**Move an entry.** `PUT /queue/entries/{entry_id}/position` takes the desired zero-based position in the resulting queue. Moving the second occurrence to position 0 makes it the next item to play. The remaining entries keep their relative order.

```bash
tv_curl -X PUT --json '{"position":0}' "$API_URL/queue/entries/entry_8/position"
```

`200 OK`:

```json
{"entry_id":"entry_8","position":0}
```

**Remove an entry.** `DELETE /queue/entries/{entry_id}` takes an empty body and returns `204 No Content` with an empty body. This example removes the second occurrence added above. The first occurrence (`entry_7`) remains queued.

```bash
tv_curl -X DELETE "$API_URL/queue/entries/entry_8"
```

Move and remove return `404 not_found` if the entry is no longer in the active queue. A non-integer position or one outside the queue returns `422 invalid_argument`. Fetch the queue again if another phone changed it during editing.

## Favourites, watchlist and playlists

These are the active profile's own lists. `GET /favourites` and `GET /watchlist` return `{"active_profile_id":"2","items":[…]}`; each item has `media_kind`, `media_id`, `title` and `available`. Items that are restricted or no longer in the library are left out. `PUT` and `DELETE` on `/favourites/{media_kind}/{media_id}` or `/watchlist/{media_kind}/{media_id}` add and remove one, with `204 No Content`; repeating either is harmless. The watchlist takes films and series only (`422 invalid_argument` otherwise).

`GET /playlists` returns each playlist's `playlist_id` and `name`. `GET /playlists/{playlist_id}` returns its `name` and `items` in order. Another profile's playlist returns `404 not_found`.

```bash
tv_curl -X PUT "$API_URL/favourites/track/42"
tv_curl "$API_URL/favourites"
tv_curl "$API_URL/playlists"
```

## Select the TV profile

`GET /profiles` takes an empty body. It returns the enabled profiles in the TV picker and the active profile ID (`null` while the TV awaits its first selection). Each profile indicates whether opening it requires a PIN and whether leaving it requires a parental PIN. [Profile locks and parental control](data-model-users.md#field-dictionary)

```bash
tv_curl "$API_URL/profiles"
```

`200 OK`:

```json
{
  "active_profile_id": "2",
  "profiles": [
    {"profile_id":"3","name":"Kids","requires_entry_pin":false,"requires_exit_pin":true},
    {"profile_id":"2","name":"Alex","requires_entry_pin":true,"requires_exit_pin":false}
  ]
}
```

`PUT /profiles/active` selects the profile identified by `profile_id`. Include `exit_pin` when leaving a child profile and `entry_pin` when opening a locked profile. Both are JSON strings so leading zeroes are preserved. Omit each field when its check does not apply. For example, selecting Kids from Alex uses only the profile ID:

```bash
tv_curl -X PUT --json '{"profile_id":"3"}' "$API_URL/profiles/active"
```

`200 OK`:

```json
{"active_profile_id":"3"}
```

To switch from Kids to Alex, the request has the form `{"profile_id":"2","exit_pin":"0123","entry_pin":"0456"}`. Use the numeric PINs configured on your TV. The Bash example reads them at hidden prompts and sends the body through standard input.

```bash
read -r -s -p 'Kids exit PIN: ' exit_pin; printf '\n'
read -r -s -p 'Alex entry PIN: ' entry_pin; printf '\n'
printf '{"profile_id":"2","exit_pin":"%s","entry_pin":"%s"}' "$exit_pin" "$entry_pin" |
  tv_curl -X PUT --json @- "$API_URL/profiles/active"
unset exit_pin entry_pin
```

`200 OK`:

```json
{"active_profile_id":"2"}
```

When both PINs are required, the TV checks the exit PIN before the entry PIN and returns the first failure. The active profile changes only after all required checks pass. On a PIN error, the phone uses `error.field` to identify the prompt. A missing PIN returns `403 pin_required` without consuming an attempt. An incorrect PIN returns `403 pin_incorrect` for the first four consecutive failures.

The TV counts consecutive incorrect attempts for each profile’s entry and exit PIN separately, across all paired devices. The fifth incorrect attempt starts a 60-second cooldown and returns `429 too_many_attempts` with `Retry-After: 60`. While that PIN is in cooldown, its check returns the same error with the remaining seconds in `Retry-After`, even if the request omits the PIN. The count resets when the PIN is verified or the cooldown expires.

An unknown or disabled target returns `404 not_found`. Selecting the active profile again succeeds.

Switching saves progress, stops playback, and ends the admin session. Each paired phone refreshes the library and fetches the current TV queue. Queue behavior on profile switch is tracked separately. Admin actions require separate authentication. [Profiles and resume](../adr/017-profiles-resume-and-parental-control.md) · [Permission enforcement](users-and-permissions.md#enforcement) · [Queue behavior (#78)](https://github.com/salokino-app/Salokino/issues/78)

## Send media to the TV

Both commands return `200 OK` once the shared item starts playing. It replaces current playback and preserves the upcoming queue. Use an adult profile for the examples. A child profile cannot play unrated media (`403 profile_restricted`). [Send to TV](../adr/016-send-to-tv.md) · [Profile restrictions](../adr/017-profiles-resume-and-parental-control.md)

### Send a direct video link

`POST /share/link` accepts a JSON object with one `url` string. Supply an absolute HTTP or HTTPS URL that the TV can fetch directly as video, such as an MP4, MKV, WebM, or HLS stream. The URL must work without browser cookies or a sign-in page. The paired-device token is only for the control API. The TV fetches the media without forwarding that token.

This example uses the direct Big Buck Bunny video from the demo library. The TV needs network access to the media host. [Demo library manifest](../../scripts/demo-library/manifest.json)

```bash
tv_curl --json '{"url":"https://video.blender.org/download/web-videos/bf1f3fb5-b119-4f9f-9930-8e20e892b898-720.mp4"}' "$API_URL/share/link"
```

**200 OK**

```json
{"state":"playing"}
```

To try an unsupported link, send the watch page for the same video. A page that requires a player or extractor, an invalid URL, or an unsupported URL scheme returns `422 invalid_argument`. An unreachable media host returns `503 source_unavailable`.

```bash
tv_curl --include --json '{"url":"https://video.blender.org/videos/watch/bf1f3fb5-b119-4f9f-9930-8e20e892b898"}' "$API_URL/share/link"
```

Example `422 Unprocessable Content` response for a watch page:

```json
{"error":{"code":"invalid_argument","message":"Provide a direct video file or stream URL."}}
```

Before the player gets the address, the TV requests it itself and follows up to five redirects. Every hop must be `http` or `https` without a user name, must not resolve to the TV's loopback or to a link-local, multicast or unspecified address, and the last answer must be a video, stream playlist or binary content type. Addresses of the local network are allowed. The title shown is `Link from <host>`; the address is never sent to phones.

This check does not cover everything: libmpv then opens its own connections. It may resolve the host again, follow redirects and load the addresses a stream playlist names, including ones the check would refuse. Its protocols are limited to HTTP(S) for a link, so a playlist cannot open local files. The TV's own address on the local network is not refused.

### Upload a song

`POST /share/song` accepts `multipart/form-data` with one required file part named `file`. Send the original audio bytes and the filename. Curl supplies the multipart boundary. The v1 contract accepts MP3 (`audio/mpeg`), Ogg audio (`audio/ogg`), and PCM WAV (`audio/wav`), up to 100 MiB (104,857,600 file bytes). The TV checks the file content and plays the completed upload from temporary storage.

Set `SONG` to a readable WAV file. For an MP3 or Ogg file, change the path and the part's media type together.

```bash
SONG='./song.wav'
tv_curl --form "file=@${SONG};type=audio/wav" "$API_URL/share/song"
```

**200 OK**

```json
{"state":"playing"}
```

To try a rejected upload without preparing a file, pipe plain text to curl as the file part. Even with a WAV filename and media type, the TV rejects the content with `415 Unsupported Media Type`.

```bash
printf 'This is plain text.\n' |
  tv_curl --include --form 'file=@-;filename=song.wav;type=audio/wav' "$API_URL/share/song"
```

```json
{"error":{"code":"unsupported_media_type","message":"Upload a supported audio file."}}
```

A missing file part returns `422 invalid_argument`. A file over the size limit returns `413 upload_too_large`. The TV discards partial or rejected uploads.

The TV receives one song at a time (`409 invalid_state` for a second one), gives up after 15 seconds without data or 10 minutes in all, and stores the song under a name it generates in the `received` folder of its application data. That folder holds at most 20 songs and 500 MiB: the oldest are removed to make room, and songs older than 24 hours are removed when the app starts or receives another. The title shown is the file name sent, without folders or extension.

A link or song replaces current playback. When it ends, the TV returns to idle and the upcoming queue waits for Play.

## Subscribe to TV events

Open `GET /events` over WSS using the paired device's bearer token and trusted TV certificate. An invalid token returns `401`. The TV registers the authenticated subscription before sending `101 Switching Protocols`. From registration onward it delivers every event visible to the device in publication order or closes the connection if it cannot keep up. Each WebSocket text message contains one UTF-8 JSON object ending with a newline so curl prints one event per line.

Each object has an `event` name, an integer `revision`, and a `data` object. Event and snapshot revisions use the same sequence. Event revisions increase strictly and may have gaps. Clients compare revisions by order. Values reflect the active profile's permissions. Event payloads omit PINs, tokens, private URLs, filesystem paths, and source credentials.

The TV sends a WebSocket Ping control frame every 30 seconds. The phone replies with a matching Pong. The TV terminates the connection if the Pong has not arrived within 10 seconds. The phone treats 40 seconds without a Ping after upgrade or the last Ping as a lost connection, even while playback is idle.

| Connection ends because | TV behavior | Phone behavior |
| --- | --- | --- |
| The device token was revoked | Stop event delivery and close with `1008`. | Discard pending state and pair again. |
| The TV is shutting down | Close with `1001`. | Reconnect when the TV is available. |
| The next event would overflow this connection’s bounded send buffer | Close with `1013` before skipping an event. | Back off, then reconnect. |
| Heartbeat timeout or network loss | A close frame may never arrive. | Open a fresh subscription when connectivity returns. |

### Quick start: from library to playback

Run the [paired-device setup](#connect-a-paired-device) in both Bash terminals. In **terminal 1**, check that `curl --version` lists `wss` under Protocols. Start the listener and wait for the `101` response before sending a command. Keep it open for all seven examples. Press Ctrl+C to stop listening.

```bash
tv_curl --http1.1 --dump-header - --no-buffer "$WSS_URL/events"
```

In **terminal 2**, start with an active profile, an idle TV, and an empty queue. Browse for a playable track:

```bash
tv_curl "$API_URL/library/items?media_kind=track"
```

Choose a track from the response. In terminal 2, run the commands in examples 1 and 2 once each, in order. IDs and revisions in the examples are illustrative.

**1. Queue changes · `queue.changed`.** Replace `"42"` in the append command with the `media_id` of your chosen track. Terminal 1 receives the complete ordered list of upcoming entries. Reordering, removal, and advancing an entry into playback also publish this event. An empty queue has `entries: []`.

```bash
tv_curl --json '{"media_kind":"track","media_id":"42"}' "$API_URL/queue/entries"
```

```json
{"event":"queue.changed","revision":41,"data":{"entries":[{"entry_id":"entry_7","media_kind":"track","media_id":"42"}]}}
```

**2. Current media · `media.changed`.** Start the queued track. In terminal 1, look for the `media.changed` event identifying the track. The TV reports the now-empty queue in a separate `queue.changed` event and the `playing` state in a `playback.state` event.

```bash
tv_curl -X POST "$API_URL/playback/play"
```

The following `media.changed` event shows a library item with its media reference and title. For a shared link or upload, `origin` is `link` or `upload`, the title is a display label, and both library reference fields are `null`. When playback unloads the item, `data.media` is `null`.

```json
{"event":"media.changed","revision":42,"data":{"media":{"origin":"library","media_kind":"track","media_id":"42","title":"Twinkle Twinkle Little Star"}}}
```

The quick start is complete when terminal 1 shows your chosen track as the current media, an empty queue, and playback state `playing`. Examples 3–7 are optional.

**3. Audio and subtitle tracks · `playback.tracks`.** When the queued track starts in example 2, the TV publishes `media.changed` followed by a `playback.tracks` update with `status: "loading"`. It publishes the full track state again when discovery completes, even if both lists are empty. In terminal 2, read the same state after the ready event:

```bash
tv_curl "$API_URL/playback/tracks"
```

```json
{"event":"playback.tracks","revision":55,"data":{"status":"ready","audio_tracks":[{"id":"aud_1","label":"English"}],"subtitle_tracks":[],"audio_track_id":"aud_1","subtitle_track_id":null}}
```

Every change to either list or selected ID publishes the full object to all subscribed phones, including changes made on the TV or by another phone. Disabling subtitles sets `subtitle_track_id` to `null`. On replacement, repeat the loading and ready sequence for the new item and discard discovery results for the previous item. On unload, follow `media.changed` with the idle track state. A reconnecting phone installs `tracks` from the snapshot before applying newer events.

**4. Playback state · `playback.state`.** Pause the track. A change to the transport state (`idle`, `playing`, or `paused`) or the volume publishes both values together.

```bash
tv_curl -X POST "$API_URL/playback/pause"
```

```json
{"event":"playback.state","revision":56,"data":{"state":"paused","volume":35}}
```

**5. Playback progress · `playback.progress`.** For a seekable track longer than 30 seconds, seek while paused to see the resulting position. The TV also reports progress about once per second while playing and when the current media changes. An unknown duration is `null`. An idle player reports position 0 and duration `null`.

```bash
tv_curl -X PUT --json '{"position_ms":30000}' "$API_URL/playback/position"
```

```json
{"event":"playback.progress","revision":57,"data":{"position_ms":30000,"duration_ms":120000}}
```

**6. Active profile · `profile.changed`.** From an adult profile, switch to another enabled, unlocked profile. For other lock combinations use the [profile selection examples](#select-the-tv-profile). On an actual switch, the TV sends this event before updates for the incoming profile. Each phone clears its outgoing profile views and refreshes state and library data for the new profile.

```bash
tv_curl -X PUT --json '{"profile_id":"3"}' "$API_URL/profiles/active"
```

```json
{"event":"profile.changed","revision":58,"data":{"active_profile_id":"3"}}
```

**Library changes · `library.changed`.** After a scan, a metadata update or a change of a list or of the parental rules, the TV sends this event with empty `data`. Fetch the views on screen again.

**7. Source status · `source.status`.** To try recovery, start with a configured, offline test share visible to the active profile. While the curl listener is running, bring the test share online and let the TV retry. Terminal 1 receives the new status for that source. The four values are `online`, `offline`, `credentials_refused`, and `share_not_found`. [Network share failure handling](../adr/020-network-share-discovery-and-failures.md)

```json
{"event":"source.status","revision":65,"data":{"source_id":"2","status":"online"}}
```

### Refresh state after connecting or reconnecting

`GET /state` over HTTPS takes an empty body and returns `200 OK` with one consistent snapshot. Its `revision` includes all changes through that point. In terminal 2, read the snapshot while terminal 1 is listening.

```bash
tv_curl "$API_URL/state"
```

Example after the profile switch and source recovery:

```json
{
  "revision": 65,
  "active_profile_id": "3",
  "playback": {"state":"idle","volume":35},
  "progress": {"position_ms":0,"duration_ms":null},
  "media": null,
  "tracks": {"status":"idle","audio_tracks":[],"subtitle_tracks":[],"audio_track_id":null,"subtitle_track_id":null},
  "entries": [],
  "sources": [{"source_id":"2","status":"online"}]
}
```

1. Buffer events from the moment the socket opens. After receiving `101`, fetch `GET /state` while continuing to buffer. On a profile switch, clear the outgoing profile’s views and begin a fresh snapshot fetch on the current subscription.
2. Install the snapshot for the current attempt. Use its revision as the starting point. For buffered and subsequent events alike, apply only revisions higher than the last installed or applied revision, in arrival order.
3. If the socket closes or the phone’s event buffer fills, abandon the buffer and any pending snapshot response from that attempt. Close the old socket if still open. On reconnect, repeat from step 1 with a fresh snapshot. A `1008` close or `401 invalid_token` requires pairing again first.

[Shared interface rules](interfaces.md#shared-rules)

## Implementation status

The TV serves navigation, play, pause, stop, start, position, volume, the tracks and their selection, library browsing, search and details, the queue, favourites, watchlist and playlists, sharing of links and songs, `GET /state` and `GET /events` with `profile.changed`, `media.changed`, `queue.changed`, `library.changed`, `source.status`, `playback.tracks`, `playback.state` and `playback.progress`. Text input and profile listing and selection are not served yet: their paths return `404`.

- `GET /queue`, `queue.changed` and the snapshot list only the entries the active profile may see; positions refer to that list. Switching the profile empties the queue.
- Listening progress of music and podcasts is not saved, so they start from the beginning.
- A local source is `online` while its folder can be read and `offline` otherwise. A network share reports the state last seen by the TV: `online`, `offline` (also until its first check), `credentials_refused` or `share_not_found`.
- A video of the videos folder that belongs to no source is not listed.
- While the admin settings are unlocked on the TV, `POST /navigation` returns `403 profile_restricted`, so a phone cannot act with the PIN entered at the TV.
- Playback commands return `403 profile_restricted` while no profile is selected.
- While playing, such a video has `media_kind` and `media_id` set to `null`.
- On a list of options, the Enter key selects the next option.
- A key does what it does on the TV. While the next episode prompt is showing, the first `back` cancels autoplay and playback goes on; the next one leaves the player.

