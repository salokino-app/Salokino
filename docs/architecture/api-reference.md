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

## Navigation

`POST /navigation` sends one key press to the TV's focused screen. The request is a JSON object with one `key` string. Arrows move focus, Enter activates the focused control, and Back invokes the current screen's back action. The TV returns `204 No Content` with an empty body after handling the key, including when focus is already at the edge. [Focus and text input](../adr/019-screen-reader-and-text-input.md)

Run the command for the key you want to try. The examples use curl 7.82 or later. Each `--json` argument is the complete request body.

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
| `PUT /playback/position` | `{"position_ms":30000}` | `200 OK` · `{"position_ms":30000}` |
| `PUT /volume` | `{"volume":35}` | `200 OK` · `{"volume":35}` |

Play resumes the current item or starts the first queue entry when the player is idle. Pause keeps the current position. Repeating either command after it succeeds returns the same state. Play with an empty queue and no current item, or pause with no current item, returns `409 invalid_state`.

Seek sets an absolute position and preserves the playing or paused state. The response reports the position the player reached. An idle player or a non-seekable stream returns `409 invalid_state`. A negative or fractional position, or a position beyond a known duration, returns `422 invalid_argument`. Volume is an absolute integer from 0 through 100 and can be set while idle. Values outside that range or fractional values return `422 invalid_argument`.

```bash
tv_curl -X POST "$API_URL/playback/play"
tv_curl -X POST "$API_URL/playback/pause"
tv_curl -X PUT --json '{"position_ms":30000}' "$API_URL/playback/position"
tv_curl -X PUT --json '{"volume":35}' "$API_URL/volume"
```

### Audio and subtitle tracks

Call `GET /playback/tracks` with an empty request body after loading media. Use the returned IDs for that item and fetch them again when the media changes. Each list can be empty. A selected ID of `null` means no track of that kind is active.

```bash
tv_curl "$API_URL/playback/tracks"
```

Example `200 OK` response for media with English audio and optional French subtitles:

```json
{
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

Replace the example IDs with IDs from the corresponding list. Track operations return `409 invalid_state` with no current media. A string ID absent from the requested list returns `404 not_found`. Only the subtitle selector accepts `null`.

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

Results are ordered by title with the media reference as a tie-breaker. `limit` defaults to 50 (range 1–100) and `offset` defaults to 0 (a nonnegative integer). Pass the returned `next_offset` with the same filter for the next page. A value of `null` marks the last page. An empty page returns `200 OK` with an empty `items` array. An unknown kind or invalid pagination value returns `422 invalid_argument`.

```bash
tv_curl "$API_URL/library/items?media_kind=track&limit=10&offset=0"
```

Example `200 OK` for a profile with one visible track:

```json
{
  "items": [
    {"media_kind":"track","media_id":"track_42","title":"Twinkle Twinkle Little Star"}
  ],
  "next_offset": null
}
```

## Manage the queue

The queue lists upcoming entries in playback order. Starting an entry moves it from the queue into current playback. Editing the upcoming queue leaves the current item playing. Phones controlling the same active profile share its queue.

**Append an item.** Send the `media_kind` and `media_id` returned by the library to `POST /queue/entries`. Each successful POST appends one occurrence and returns `201 Created` with its new entry ID. Adding an item leaves playback in its current state. Unknown media returns `404 not_found`. A profile restriction returns `403 profile_restricted`.

```bash
tv_curl --json '{"media_kind":"track","media_id":"track_42"}' "$API_URL/queue/entries"
```

```json
{"entry_id":"entry_7","media_kind":"track","media_id":"track_42"}
```

**Inspect the queue.** Call `GET /queue` with an empty body. To try reordering, append the same track a second time. Starting from an empty queue, the response then looks like this. Substitute your TV's entry IDs in the remaining commands.

```bash
tv_curl "$API_URL/queue"
```

`200 OK`:

```json
{
  "entries": [
    {"entry_id":"entry_7","media_kind":"track","media_id":"track_42"},
    {"entry_id":"entry_8","media_kind":"track","media_id":"track_42"}
  ]
}
```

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

## Select the TV profile

`GET /profiles` takes an empty body. It returns the enabled profiles in the TV picker and the active profile ID (`null` while the TV awaits its first selection). Each profile indicates whether opening it requires a PIN and whether leaving it requires a parental PIN. [Profile locks and parental control](data-model-users.md#field-dictionary)

```bash
tv_curl "$API_URL/profiles"
```

`200 OK`:

```json
{
  "active_profile_id": "profile_kids",
  "profiles": [
    {"profile_id":"profile_kids","name":"Kids","requires_entry_pin":false,"requires_exit_pin":true},
    {"profile_id":"profile_alex","name":"Alex","requires_entry_pin":true,"requires_exit_pin":false}
  ]
}
```

`PUT /profiles/active` selects the profile identified by `profile_id`. Include `exit_pin` when leaving a child profile and `entry_pin` when opening a locked profile. Both are JSON strings so leading zeroes are preserved. Omit each field when its check does not apply. For example, selecting Kids from Alex uses only the profile ID:

```bash
tv_curl -X PUT --json '{"profile_id":"profile_kids"}' "$API_URL/profiles/active"
```

`200 OK`:

```json
{"active_profile_id":"profile_kids"}
```

To switch from Kids to Alex, the request has the form `{"profile_id":"profile_alex","exit_pin":"0123","entry_pin":"0456"}`. Use the numeric PINs configured on your TV. The Bash example reads them at hidden prompts and sends the body through standard input.

```bash
read -r -s -p 'Kids exit PIN: ' exit_pin; printf '\n'
read -r -s -p 'Alex entry PIN: ' entry_pin; printf '\n'
printf '{"profile_id":"profile_alex","exit_pin":"%s","entry_pin":"%s"}' "$exit_pin" "$entry_pin" |
  tv_curl -X PUT --json @- "$API_URL/profiles/active"
unset exit_pin entry_pin
```

`200 OK`:

```json
{"active_profile_id":"profile_alex"}
```

Rust checks both applicable locks before changing profiles. A missing or incorrect required PIN returns `403 profile_restricted` and keeps the current profile, playback, and queue intact. An unknown or disabled target returns `404 not_found`. Selecting the already active profile succeeds without a switch.

A successful switch saves the outgoing profile's progress, stops its playback, and exposes the incoming profile's queue. Every paired phone follows the new active profile, discards the previous library and queue views, and fetches fresh data. Any admin session ends on a switch. Admin actions require separate authentication. [Profiles and resume](../adr/017-profiles-resume-and-parental-control.md) · [Permission enforcement](users-and-permissions.md#enforcement)

## Send media to the TV

Both commands start the shared media on the TV. A `200 OK` means the player has started the new item, replacing any current playback. Upcoming queue entries retain their order. The TV applies the active profile's playback restrictions before starting the item. Sharing unrated media under a child profile returns `403 profile_restricted`. Use an adult profile to try the examples below. [Send to TV](../adr/016-send-to-tv.md) · [Profile restrictions](../adr/017-profiles-resume-and-parental-control.md)

### Send a direct video link

`POST /share/link` accepts a JSON object with one `url` string. Supply an absolute HTTP or HTTPS URL that the TV can fetch directly as video, such as an MP4, MKV, WebM, or HLS stream. The URL must work without browser cookies or a sign-in page. The paired-device token is only for the control API. The TV fetches the media without forwarding that token.

This example uses the direct Big Buck Bunny video from the demo library. The TV needs network access to the media host. [Demo library manifest](../../scripts/demo-library/manifest.json)

```bash
tv_curl --json '{"url":"https://video.blender.org/download/web-videos/bf1f3fb5-b119-4f9f-9930-8e20e892b898-720.mp4"}' "$API_URL/share/link"
```

A successful request returns `200 OK` with the playback state.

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

### Upload a song

`POST /share/song` accepts `multipart/form-data` with one required file part named `file`. Send the original audio bytes and the filename. Curl supplies the multipart boundary. The v1 contract accepts MP3 (`audio/mpeg`), Ogg audio (`audio/ogg`), and PCM WAV (`audio/wav`), up to 100 MiB (104,857,600 file bytes). The TV checks the file content and plays the completed upload from temporary storage.

Set `SONG` to a readable WAV file. For an MP3 or Ogg file, change the path and the part's media type together.

```bash
SONG='./song.wav'
tv_curl --form "file=@${SONG};type=audio/wav" "$API_URL/share/song"
```

After the full upload arrives and playback starts, the server returns `200 OK`.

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

## Subscribe to TV events

Open `GET /api/v1/events` over WSS using the paired device's bearer token and trusted TV certificate. The TV subscribes the phone to changes as soon as the upgrade succeeds (`101 Switching Protocols`). An invalid token returns HTTP `401` before the upgrade. The server sends one UTF-8 JSON object per WebSocket text message, followed by a newline inside the message so curl displays each event on its own line.

Each object has an `event` name, an integer `revision`, and a `data` object. The TV assigns a strictly increasing revision to each published event and delivers events in that order on a connection. Values reflect the active profile's permissions. Event payloads omit PINs, tokens, private URLs, filesystem paths, and source credentials.

### Try the stream in two terminals

Run the [paired-device setup](#connect-a-paired-device) in both Bash terminals. In **terminal 1**, check that `curl --version` lists `wss` under Protocols. Start the listener and wait for the `101` response before sending a command. Keep it open for all six examples. Press Ctrl+C to stop listening.

```bash
tv_curl --http1.1 --dump-header - --no-buffer "$WSS_URL/events"
```

In **terminal 2**, try the actions below. The example sequence starts with an idle TV, an empty queue, volume 35, and a visible, seekable track longer than 30 seconds. Substitute IDs from your library and profile picker. Revisions, durations, and positions in the sample output are illustrative.

**1. Queue changes · `queue.changed`.** Append the track. Terminal 1 receives the complete ordered list of upcoming entries. Reordering, removal, and advancing an entry into playback also publish this event. An empty queue has `entries: []`.

```bash
tv_curl --json '{"media_kind":"track","media_id":"track_42"}' "$API_URL/queue/entries"
```

```json
{"event":"queue.changed","revision":41,"data":{"entries":[{"entry_id":"entry_7","media_kind":"track","media_id":"track_42"}]}}
```

**2. Current media · `media.changed`.** Start the queued track. The TV publishes its current media, the shortened queue, and the new playback state. Library items carry their media reference and title. For a shared link or upload, `origin` is `link` or `upload`, the title is a display label, and both library reference fields are `null`. When playback unloads the item, `data.media` is `null`.

```bash
tv_curl -X POST "$API_URL/playback/play"
```

```json
{"event":"media.changed","revision":42,"data":{"media":{"origin":"library","media_kind":"track","media_id":"track_42","title":"Twinkle Twinkle Little Star"}}}
```

**3. Playback state · `playback.state`.** Pause the track. A change to the transport state (`idle`, `playing`, or `paused`) or the volume publishes both values together.

```bash
tv_curl -X POST "$API_URL/playback/pause"
```

```json
{"event":"playback.state","revision":46,"data":{"state":"paused","volume":35}}
```

**4. Playback progress · `playback.progress`.** Seek while paused to see the resulting position. The TV also reports progress about once per second while playing and when the current media changes. An unknown duration is `null`. An idle player reports position 0 and duration `null`.

```bash
tv_curl -X PUT --json '{"position_ms":30000}' "$API_URL/playback/position"
```

```json
{"event":"playback.progress","revision":47,"data":{"position_ms":30000,"duration_ms":120000}}
```

**5. Active profile · `profile.changed`.** From an adult profile, switch to another enabled, unlocked profile. For other lock combinations use the [profile selection examples](#select-the-tv-profile). On an actual switch, the TV sends this event before updates for the incoming profile. Each phone clears its outgoing profile views and refreshes state and library data for the new profile.

```bash
tv_curl -X PUT --json '{"profile_id":"profile_kids"}' "$API_URL/profiles/active"
```

```json
{"event":"profile.changed","revision":48,"data":{"active_profile_id":"profile_kids"}}
```

**6. Source status · `source.status`.** To try recovery, start with a configured, offline test share visible to the active profile. While the curl listener is running, bring the test share online and let the TV retry. Terminal 1 receives the new status for that source. The four values are `online`, `offline`, `credentials_refused`, and `share_not_found`. [Network share failure handling](../adr/020-network-share-discovery-and-failures.md)

```json
{"event":"source.status","revision":55,"data":{"source_id":"source_2","status":"online"}}
```

### Refresh state after connecting or reconnecting

`GET /state` over HTTPS takes an empty body and returns `200 OK` with one consistent snapshot. Its `revision` includes all changes through that point. In terminal 2, read the snapshot while terminal 1 is listening.

```bash
tv_curl "$API_URL/state"
```

Example after the profile switch and source recovery:

```json
{
  "revision": 55,
  "active_profile_id": "profile_kids",
  "playback": {"state":"idle","volume":35},
  "progress": {"position_ms":0,"duration_ms":null},
  "media": null,
  "entries": [],
  "sources": [{"source_id":"source_2","status":"online"}]
}
```

On first connect, reconnect, or a profile change, the phone buffers events from the open socket while fetching the snapshot. It installs the snapshot, discards buffered events at or below its revision, then applies newer events in arrival order. For example, if `GET /state` returns revision 55, a buffered source update at 55 is already included and an update at 56 must be applied. If the socket drops during the fetch, discard that fetch and buffer, reconnect, and repeat. The new snapshot covers changes missed during disconnection. [Shared interface rules](interfaces.md#shared-rules)
