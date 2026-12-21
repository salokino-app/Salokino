# Design

## Wireframes

[wireframes.html](wireframes.html) holds the low-fidelity wireframes of the desktop TV app and of the Android remote (#9). Open the file in a web browser: it is a single page with no build step. Screens are drawn at their real size (1920 × 1080 for the TV, 390 × 844 for the phone) and scaled to fit the window.

The page covers:

1. Start: first launch, profile picker, profile creation with the number pad for the PIN, and the PIN screen.
2. Home screen (preview panel, then rows) and the empty library.
3. Library pages, search with the on-screen keyboard, and My list (favourites, playlists, downloads).
4. Detail pages for series, films, albums, podcasts and extensions, and the "More" menu.
5. Playback: video bar, audio and subtitles, next episode, music with lyrics, errors, media sent from a phone.
6. Settings: my profile, profiles, parental control, sources, extensions and permissions, remote and phones, appearance, storage, about.
7. The phone remote: discovery, pairing, remote control, now playing, send to TV, text input, profile switch, errors.
8. Navigation rules, focus state and text sizes.
9. A table that maps each interface requirement of the brief to its screens.

Each section lists the keys of its screens (arrows, Enter and Back). Team choices are listed under "Decided".

### Conventions

* Yellow labels are annotations, not part of the interface.
* Greyed elements with a dashed outline are admin only: shown to admins, hidden for viewers.
* Text in brackets, such as `[Film title]`, stands for real data.
* Colours and type are neutral placeholders: the look comes with the graphic charter ([PD-002](../project_decision/002-product-name-and-graphic-charter.md)) and the themes ([PD-003](../project_decision/003-themes.md)).

### Sources

The screens follow the brief, the [ADRs](../adr/README.md), the [users and profiles data model](../architecture/data-model-users.md), the [extension package](../architecture/extension-package.md), [offline downloads](../architecture/offline-downloads.md) and the [remote control API](../architecture/api-reference.md). When one of them changes, update the wireframes in the same pull request.
