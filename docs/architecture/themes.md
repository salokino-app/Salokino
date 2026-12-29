# Themes

A theme is a JSON file of data ([ADR-011](../adr/011-theme-definition.md)). It sets colours, typography and the home-screen layout; it cannot run code, load a resource or change what a component does. The two designs are **proposed, awaiting team approval** ([PD-003](../project_decision/003-themes.md)).

## Files

| File | Content |
|---|---|
| `themes/theme.schema.json` | JSON Schema (draft 2020-12) of version 1 |
| `themes/dark.json`, `themes/light.json` | The two bundled designs |
| `themes/examples/valid/`, `themes/examples/invalid/` | Examples checked by the tests |
| `apps/desktop/src-tauri/src/theme.rs` | Validation and selection in Rust |
| `apps/desktop/src/theme/` | Applies a theme to the interface |

## Format

| Property | Values |
|---|---|
| `schemaVersion` | `1` |
| `id` | Lowercase letters, digits and `-`, 32 characters at most |
| `name` | Letters, digits, spaces and `' ( ) -`, 40 characters at most |
| `colorScheme` | `dark` or `light` (styles native controls) |
| `colors` | `background`, `surface`, `surfaceFocus`, `text`, `textSecondary`, `line`, `focus`, `accent`, `onAccent`, `error`, each `#RRGGBB` |
| `typography.fontFamily` | `inter`, `atkinson-hyperlegible` (both bundled) or `system` |
| `typography` sizes, in pixels on a 1920 × 1080 screen | `bodyPx` 24–32, `secondaryPx` 20–28, `rowTitlePx` 28–44, `titlePx` 40–72 |
| `layout.home` | `preview-rows` (preview of the focused title above horizontal rows) or `grid` (every section as a wrapping grid) |
| `layout.navigation` | `top` (bar above the page) or `side` (menu on the left) |
| `focus` | `ringPx` 4–10, `offsetPx` 0–12, `scale` 1–1.15 |
| `motion.focusMs` | 0–200, duration of the focus transition |

Every property is required and no other property is accepted.

## Validation

Rust rejects a theme, with a reason that names the property, when it is larger than 16 KiB, is not JSON, does not match the schema, or misses a contrast ratio (WCAG 2.x):

- 4.5:1 for `text` on `background`, `surface` and `surfaceFocus`; `textSecondary` on `background` and `surface`; `accent` on `background`; `onAccent` on `accent`; `error` on `background` and `surface`.
- 3:1 for `focus` and `line` on `background` and `surface`.

`textSecondary` and `error` are not guaranteed on `surfaceFocus`: components write focused content in `text`.

No string can carry code or a URL: colours are hexadecimal, choices are closed lists, and `name` excludes markup characters.

## Compatibility

`schemaVersion` changes when a property is added, removed or changes meaning. The application reads the versions it knows and rejects any other, so an old application never applies part of a newer theme. A rejected theme is replaced by the default one, with an explanation.

## Selection and switching

The bundled themes are built into the application; no other file is read.

- A profile picks its theme in **Settings › Theme**. The choice is stored in the library database and applies at once, without a restart.
- A profile without a preference uses the installation default: the `ui.default_theme` row of `app_setting`, else `dark`. An admin changes it under **Settings**, after entering the PIN (`library_set_default_theme`, `ManageSettings`).
- The theme is read again when the active profile changes.
- An unknown or invalid theme is replaced by the default one, and the reason is shown as an alert. If no definition is valid, the interface keeps the built-in style of `styles.css`, which matches `dark`.

The interface receives CSS variables and two layout choices. Switching changes styles only: the player is not reloaded and the focused item stays focused.

## What themes do not change

These belong to the components, so that no theme can remove them:

| Case | Rule, in both designs |
|---|---|
| Focus | Ring in `focus`, growth by `focus.scale`, bold label |
| Selected | Check mark and a state for screen readers, on `accent` |
| Error state | Message announced as an alert, with a bar on its left side as well as the `error` colour |
| Empty state | A sentence in `textSecondary` on `background`, with the action that fills the screen when there is one |
| Extension widgets | Drawn by the host with the same components: `surface`, `text`, `line`, `focus` and `error` of the active theme ([ADR-018](../adr/018-extension-system-design.md)) |
| Reduced motion | No focus growth animation and no transition, whatever `motion.focusMs` says |
| Video controls | The bar is always light on a dark scrim, because it sits on the picture. Its panels (tracks, next episode, errors) follow the theme |

## The two designs

| | Salokino Dark (`dark`, default) | Salokino Light (`light`) |
|---|---|---|
| Home | Preview panel and rows | Grid |
| Navigation | Top bar | Side menu |
| Font | Inter | Atkinson Hyperlegible |
| Screen title | 48 px | 56 px |
| Focus | 6 px white ring, scale 1.08 | 6 px near-black ring, scale 1.05 (grid tiles are closer) |
| Colours and contrast | [Graphic charter](../branding/charter.md#1-colours) | [Graphic charter](../branding/charter.md#1-colours) |
