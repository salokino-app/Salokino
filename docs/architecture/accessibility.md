# Text size, motion and states

## Desktop

**Settings › Text and motion** applies to the active profile, at once, in both [themes](themes.md), and is stored in `playback_profile.accessibility` in the library database.

| Preference | Values | System setting |
|---|---|---|
| Text size | 100, 115, 130, 150 % of the size of the theme | Independent of it. The theme sizes follow the window width, so the text-only scaling of the system is not relied on: use this setting |
| Reduce motion | Off, On | Added to it. When the system asks for reduced motion (`prefers-reduced-motion`), motion is reduced whatever the application says; the application can only reduce more |

Reduced motion removes every CSS transition and animation: the focus growth is immediate, the player bar does not fade, and the moving bar of a scan is hidden (its text remains). The video itself is content and is not affected. The interface has no flashing content.

With larger text, rows use wider tiles, text wraps, the navigation and player buttons go to more lines, and menus scroll to the focused entry.

States never rely on colour alone: the current tab and selected filters are underlined, selected settings have a check mark, unavailable titles say "Source unavailable" and have a dashed outline, and errors are announced as alerts and carry a side bar. Focus is a ring, growth and bold text.

## Android

The only screen today is the placeholder of the remote. Its text follows the system font size and the screen scrolls instead of clipping. It has no control and no animation. Discovery, pairing, browsing and sharing screens are not on this branch: 48 dp controls, TalkBack names and order, and reduced motion have to be met and checked when they arrive.

## Checks

| Journey | How it was checked | Result |
|---|---|---|
| Choose 150 % and reduce motion with the keyboard, in both themes; focus stays | Automated (`App.test.tsx`) | Passes |
| Home, settings and track menu at 150 % on 1920 × 1080, both themes | Screenshots of the interface in Chromium with simulated Rust commands | No clipped text; menus and pages scroll |
| The same on Linux (WebKitGTK) and Windows (WebView2), on a television at 3 m, with a screen reader | To be done by hand | Not done |
| Android at the largest system font size, with TalkBack | To be done on a device | Not done |
