# Salokino graphic charter

**Status:** Draft (issue #8, PD-002). The values come from the wireframes (#111) and the logo work (#114). Nothing here is final until the team reviews it. PDF: [charter.pdf](charter.pdf).

## 1. Colours

Two palettes: dark (default, for a TV in a living room) and light (theme 2). The choice of these two designs is **proposed, awaiting team approval** ([PD-003](../project_decision/003-themes.md)).

| Role | Dark | Light | Used for |
|---|---|---|---|
| Background | `#16181C` | `#FFFFFF` | Screen background |
| Surface | `#2A2E35` | `#EEF0F3` | Tiles, buttons, fields, panels |
| Surface, focused | `#3A3F47` | `#DCE0E6` | Focused tile |
| Text | `#F2F2F2` | `#16181C` | Titles and body text |
| Text, secondary | `#9AA1AB` | `#4A505A` | Hints, metadata, labels |
| Line | `#777F8A` | `#6B737E` | Field borders, progress track |
| Focus ring | `#FFFFFF` | `#16181C` | Focus outline |
| Accent (brand amber) | `#FFB020` | `#8A5300` | Selected item, progress |
| Second accent (brand teal) | `#2EC4B6` | `#00665C` | Logo beam, highlights |
| Text on the accent | `#16181C` | `#FFFFFF` | Label of a selected item |
| Error | `#FF6B6B` | `#A4221B` | Error text, always with an icon or the word "Error" |

WCAG 2.x contrast ratios. `node scripts/check-contrast.mjs` checks every line of these tables: 4.5:1 for text, 3:1 for non-text (focus ring, borders).

| Dark pair | Ratio | Light pair | Ratio |
|---|---|---|---|
| `#F2F2F2` on `#16181C` | 15.9:1 | `#16181C` on `#FFFFFF` | 17.8:1 |
| `#9AA1AB` on `#16181C` | 6.8:1 | `#4A505A` on `#FFFFFF` | 8.1:1 |
| `#F2F2F2` on `#2A2E35` | 12.2:1 | `#16181C` on `#EEF0F3` | 15.6:1 |
| `#9AA1AB` on `#2A2E35` | 5.2:1 | `#4A505A` on `#EEF0F3` | 7.1:1 |
| `#F2F2F2` on `#3A3F47` | 9.5:1 | `#16181C` on `#DCE0E6` | 13.4:1 |
| `#FFB020` on `#16181C` | 9.7:1 | `#8A5300` on `#FFFFFF` | 6.3:1 |
| `#2EC4B6` on `#16181C` | 8.2:1 | `#00665C` on `#FFFFFF` | 6.9:1 |
| `#16181C` on `#FFB020` | 9.7:1 | `#FFFFFF` on `#8A5300` | 6.3:1 |
| `#FF6B6B` on `#16181C` | 6.4:1 | `#A4221B` on `#FFFFFF` | 7.4:1 |
| `#FF6B6B` on `#2A2E35` | 4.9:1 | `#A4221B` on `#EEF0F3` | 6.5:1 |
| `#FFFFFF` on `#16181C` | 17.8:1 (non-text) | `#16181C` on `#FFFFFF` | 17.8:1 (non-text) |
| `#777F8A` on `#16181C` | 4.4:1 (non-text) | `#6B737E` on `#FFFFFF` | 4.8:1 (non-text) |
| `#777F8A` on `#2A2E35` | 3.4:1 (non-text) | `#6B737E` on `#EEF0F3` | 4.2:1 (non-text) |

Amber (1.7:1 on white) and teal cannot be text colours on a light background, hence the darker accents. In the dark palette, do not write accent or error text on a focused tile.

Each logo colour family can also become a colour theme (`themes/index.html`, values with light variants in `themes/themes.json`, checked by the same script). **Proposed, awaiting team approval:** ship only the default amber and teal in the first version, and keep the other families for later.

## 2. Typography

- **Fonts:** Inter (dark theme) and Atkinson Hyperlegible (light theme, designed for low vision), both under the SIL Open Font License 1.1, which allows redistribution with the app. Fallback: `system-ui, sans-serif`.
- **TV (1920×1080 reference):** body 24 px, secondary text 20 px minimum, row titles 32 px, screen titles 48 px. No text under 20 px, so it stays readable at 3 m.
- **Phone:** body 17 px, labels 14 px.
- **Docs and web pages:** body 16 px, line height 1.55.
- The text must still fit when the system text size is raised.

## 3. Focus and states

Colour never carries the information alone:

| State | Shown by |
|---|---|
| Focus | 6 px outline in the focus ring colour, 8 px offset, the tile grows (×1.08) and its label turns bold. No growth animation when reduced motion is on. |
| Selected | A check mark icon and the word "Selected" for screen readers. |
| Error | An error icon, a text message and the error colour. |
| Disabled | Lower opacity and a dashed outline, and the screen reader says "unavailable". |

## 4. Layout

- TV: 1920×1080 reference, safe area of 96 px on the sides and 54 px at the top and bottom (5 %): no text or focusable element outside it.
- Tiles: corner radius 16 px. Progress bar: 8 px high.
- Phone: touch targets of at least 48×48 px, corner radius 12 px.

## 5. Logo

Proposal C (lens and beam) was picked in #114; variants are in `logo/c/index.html`.

**Proposed, awaiting team approval:** amber lens and teal beam (`amber-teal`), flat version everywhere (`effect-flat-*.svg`), with the fading-beam effect (`effect-gradient-*.svg`) only on the splash and about screens.

- **Clear space:** around the logo, at least the lens radius (about a third of the mark height).
- **Minimum size:** mark 24 px high on screen, wordmark 120 px wide. Favicons and the system tray (16 px) use the flat or one-colour version.
- **Effects** only at 64 px and above.
- **Forbidden:** changing the shape or the proportions, rotating it, using colours outside the approved palettes, mixing two effects, putting it on a busy image without the dark plate, or on a background where it falls under 3:1.

## Before closing #8 (needs people)

- [ ] Team approval of the logo colours, the effect, the two themes and the colour families.
- [ ] Check the TV font sizes on a real screen at 3 m.
- [ ] Teammate review of this charter and its PDF.
