# Salokino graphic charter

**Status:** Draft (issue #8, PD-002). The values come from the wireframes (#111) and the logo work (#114). Nothing here is final until the team reviews it.

## 1. Colours

The default theme is dark, made for a TV in a living room. The light theme (theme 2, PD-003) is still to do.

| Role | Hex | Used for |
|---|---|---|
| Background | `#16181C` | Screen background (TV and phone) |
| Surface | `#2A2E35` | Tiles, buttons, fields |
| Surface, focused | `#3A3F47` | Focused tile |
| Text | `#F2F2F2` | Titles and body text |
| Text, secondary | `#9AA1AB` | Hints, metadata, labels |
| Line | `#5A616B` | Field borders, progress track |
| Focus ring | `#FFFFFF` | Focus outline |
| Brand amber | `#FFB020` | Logo lens, main accent |
| Brand teal | `#2EC4B6` | Logo beam, second accent |
| Error | `#FF6B6B` | Error icon and text, always with an icon |

Contrast ratios (WCAG 2.x), checked with a script:

| Text / background | Ratio | Result |
|---|---|---|
| `#F2F2F2` on `#16181C` | 15.9:1 | Body text OK |
| `#9AA1AB` on `#16181C` | 6.8:1 | Body text OK |
| `#F2F2F2` on `#2A2E35` | 12.2:1 | Body text OK |
| `#9AA1AB` on `#2A2E35` | 5.2:1 | Body text OK |
| `#F2F2F2` on `#3A3F47` | 9.5:1 | Body text OK |
| `#FFB020` on `#16181C` | 9.7:1 | Body text OK |
| `#2EC4B6` on `#16181C` | 8.2:1 | Body text OK |
| `#16181C` on `#FFB020` | 9.7:1 | Text on an amber button OK |
| `#FF6B6B` on `#16181C` | 6.4:1 | Body text OK |
| `#FFFFFF` focus ring on `#16181C` | 17.8:1 | Non-text, needs 3:1, OK |
| `#5A616B` field border on `#16181C` | 2.8:1 | Below 3:1: to fix before final |

On a light background, amber (1.7:1) and teal fail as text colours: the light theme needs darker accents.

### Colour themes

Each colour family of the logo C can become a colour theme, chosen per profile in Settings › Appearance. The page `themes/index.html` shows Home B in eleven families, with the values in `themes/themes.json`.

- The lens colour gives the accent and tints the background and the surfaces. The beam colour is the second accent.
- The logo in the interface takes the colours of the active theme. The app icon and the installer keep the default family, since they can't change at runtime.
- The focus ring stays white in every theme, and the error colour stays `#FF6B6B`.
- A family is accepted only if every pair of the page passes: 4.5:1 for text, 3:1 for the focus ring and non-text accents. The ruby lens was lightened to `#F2557A` for that reason.
- These colours come on top of the two complete themes of PD-003 (dark with rows, light with a grid), which also change the typography and the home layout.

## 2. Typography

- **Font:** Inter, under the SIL Open Font License 1.1, which allows redistribution with the app. Fallback: `system-ui, sans-serif`.
- **TV (1920×1080 reference):** body 24 px, secondary text 20 px minimum, row titles 32 px, screen titles 48 px. No text under 20 px, so it stays readable at 3 m.
- **Phone:** body 17 px, labels 14 px.
- **Docs and web pages:** body 16 px, line height 1.55.
- The text must still fit when the system text size is raised.

## 3. Focus and states

Colour never carries the information alone:

| State | Shown by |
|---|---|
| Focus | 6 px white outline, 8 px offset, the tile grows (×1.08) and its label turns bold. No growth animation when reduced motion is on. |
| Selected | A check mark icon and the word "Selected" for screen readers. |
| Error | An error icon, a text message and the error colour. |
| Disabled | Lower opacity and a dashed outline, and the screen reader says "unavailable". |

## 4. Layout

- TV: 1920×1080 reference, safe area of 96 px on the sides and 54 px at the top and bottom (5 %): no text or focusable element outside it.
- Tiles: corner radius 16 px. Progress bar: 8 px high.
- Phone: touch targets of at least 48×48 px, corner radius 12 px.

## 5. Logo

Proposal C (lens and beam) was picked in #114. The colour and effect variants are in `logo/c/index.html`; the final colours are still to be chosen.

- **Clear space:** around the logo, at least the lens radius (about a third of the mark height).
- **Minimum size:** mark 24 px high on screen, wordmark 120 px wide. Favicons and the system tray (16 px) use the flat or one-colour version.
- **Effects** (glow, gradient, 3D) only at 64 px and above: splash screen, about page, store banner.
- **Forbidden:** changing the shape or the proportions, rotating it, using colours outside the approved palettes, mixing two effects, putting it on a busy image without the dark plate, or on a background where it falls under 3:1.

## To do before closing #8

- [ ] Pick the final logo colours and effect with the team, and which colour themes to keep.
- [ ] Add light versions of the colour themes.
- [ ] Fix the field border contrast, and define the light theme colours with their ratios.
- [ ] Check the TV font sizes on a real screen at 3 m.
- [ ] Export to PDF (1 to 2 pages) and get a teammate's review.
