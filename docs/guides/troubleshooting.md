# Troubleshooting and FAQ

See also the [user guide](user-guide.md).

## A source is offline, refused or missing

![Alert "Old drive is offline or unreachable. Check that it is switched on and connected, then retry." with a Retry button above the home screen.](images/source-offline.png)

The library stays browsable. What was saved for offline use still plays.

| Message | What to do |
| --- | --- |
| Offline or unreachable | Switch on the NAS or reconnect the drive, then **Retry**. Unreachable sources are also tried again every 30 seconds |
| Login refused | **Settings**, **Sources**, **Replace login**. If a password vault is used, unlock it first |
| Share not found | Check the share name on the server; remove the source and add it again if it was renamed |

A folder that disappears is noticed when it is next used (playback or rescan), not while the app is idle. A partial scan, with folders that cannot be read, never removes files from the library.

## Credentials and PINs

* **Forgot the admin PIN**: in the PIN window choose **Forgot the PIN?** and enter the recovery code. Without the code there is no built-in way back.
* **Forgot a viewer's PIN**: an admin uses **Set PIN** under Profiles.
* **Too many wrong tries**: wait 60 seconds.
* **No system keychain**: create a vault under **Settings**, **Credential storage**. A forgotten vault password cannot be recovered: **Delete vault**, then enter the share logins again.

## Posters, names and providers

* **No posters or summaries**: check that `TMDB_API_KEY` is set where the app is started, then **Rescan**.
* **TMDB, MusicBrainz or the Cover Art Archive cannot be reached**: the library keeps what was already saved. Scans still list files. Try again later.
* **Wrong film or series**: an admin uses **Correct information** on its page.
* **A kids profile misses a title**: unrated titles are hidden. An admin can set the age level under **Correct information**.
* **No album cover**: embed the picture in the files.
* **A podcast will not subscribe**: the address must be an `http` or `https` RSS feed without a login, at most 5 MiB.

## Playback

* **This video cannot be played**: the message below says why, usually a source that is offline or a damaged file. Back returns to the list.
* **No sound**: check the system output and the audio track (**T**).
* **A short video never resumes**: see the [progress rule](user-guide.md#watch).
* **No Download button**: only share files and podcast episodes can be downloaded.

## Phone remote

| What you see | Cause and fix |
| --- | --- |
| No TV found | Same Wi-Fi, TV app running, network discovery allowed (Linux needs Avahi). Guest and public networks often block discovery |
| Android refuses the local network search | **Open settings** and allow it |
| The TV could not be reached | Allow TCP port 8443 in the desktop computer's firewall |
| Wrong code, window closed or too many tries | Open a new pairing window on the TV; after five wrong proofs it closes |
| The certificate of the TV changed | Nothing was sent. This happens if the desktop app data was reset or another device answers. If you reset the TV yourself, **Forget this TV** and pair again; otherwise check your network first |
| The TV removed this phone | It was revoked: pair again |
| Commands refused | Choose a profile on the TV and leave the admin settings |
| Provide a direct video file or stream URL | The address is a web page, not `http`/`https`, or points to the TV itself. Send a direct file or stream address |
| A song is refused | MP3, Ogg or WAV only, at most 100 MiB |

The phone remote does not work outside your network.

## Extensions

* **Could not install a package**: it is damaged, its checksum differs from the catalogue, or it was made for another host version.
* **Disabled after repeated failures** (three in a row): the media centre keeps working. **Enable** it again under Settings, or uninstall it.
* **Could not reach its service**: check the network and retry later.

## FAQ

* **Does removing a source delete my files?** No.
* **Does Salokino need an account?** No. A TMDB key is optional.
* **What leaves my computer?** Requests to TMDB (with your key), MusicBrainz and the Cover Art Archive, the podcast feeds and media you subscribe to, and what an extension you installed is allowed to reach.
* **Is there a macOS or iOS version?** No.
* **Can the queue or music position survive a restart?** Not yet.
