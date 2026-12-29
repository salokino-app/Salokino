# Subtitle appearance and audio description

The controls are in the **Audio and subtitles** menu of the player (key T), after the track lists. Up and Down move, Enter changes the value, and each change is announced. mpv applies it at once, without reloading the file.

## Settings

| Setting | Values | mpv property | Kept |
|---|---|---|---|
| Size | Small, Medium, Large, Extra large | `sub-scale` | Per profile |
| Colour | White, Yellow, Cyan, Green | `sub-color` | Per profile |
| Background | None, Shaded, Black | `sub-back-color` (and `sub-border-style` from mpv 0.38) | Per profile |
| Timing | Steps of 0.1 s, one minute at most | `sub-delay` | Current file only |

The style is stored as JSON in `playback_profile.subtitle_style` in the library database, and applied each time a file is loaded. A missing or unreadable value means Medium, White, None. The timing offset returns to zero with every file, because it corrects one file.

Colour and background apply to plain-text subtitles (SubRip, WebVTT). Styled subtitles (ASS, SSA) keep the style of their author, and image subtitles (PGS, VobSub) keep their pixels.

## Audio description

An audio track is labelled `(audio description)`, for example `English (audio description)`, when the container flags it for the visually impaired (mpv `visual-impaired`) or its title says so ("audio description", "audiodescription", "descriptive audio", "visually impaired", or `AD` in capitals). Without a language it is named by its number: `Audio 2 (audio description)`. A description that is neither flagged nor titled cannot be recognised and keeps its ordinary label. A subtitle track flagged for the hard of hearing is labelled `(SDH)`.

## Tests

`player/subtitles.rs` renders a generated picture with a sidecar and an embedded SubRip cue through libmpv, without a window, and checks the pixels after each change. Rendering on Windows depends on running the same test there; the picture in the application window still has to be checked by hand on both systems.
