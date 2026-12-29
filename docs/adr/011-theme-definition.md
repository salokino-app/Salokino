# ADR-011: Theme-definition technology

**Status:** Accepted

## Context

Two complete themes must change colors, typography, and home-screen layout without restarting (§02-E, p. 5).

## Technology choices

Whatever the format, the React frontend (ADR-001) applies a theme by setting CSS variables and choosing layout components, which makes switching without a restart straightforward.

* A. JSON theme definitions: structured data consumed by application-owned components; needs a schema, validation, and a supported layout vocabulary.
  * Pros: read natively by the React frontend and by Rust (`serde_json`); validated with a JSON Schema; themes cannot run code.
  * Cons: no comments, less pleasant to edit by hand; layout options are limited to the vocabulary the project defines.
* B. TOML or YAML theme definitions: configuration-oriented text formats; needs a parser, validation, and runtime application of the values.
  * Pros: easier to write by hand, with comments; same safety as JSON.
  * Cons: an extra parser, either in the Rust core (sending the result to the frontend as JSON) or in the frontend; validation must still be written.
* C. Framework-native styling: QML styling for Qt or CSS variables/stylesheets for a web-based desktop UI; ties themes to ADR-001 and requires control over executable theme content.
  * With the chosen stack: CSS stylesheets and variables.
  * Pros: full CSS power (grid layouts, fonts, animations) with no format to design.
  * Cons: a theme can break or hide the interface, including accessibility features; CSS can load external resources. Acceptable if only the team writes themes, risky if users or extensions can install them.

## Decision

**A. JSON theme definitions.**

* Read natively by the React frontend and by Rust (`serde_json`), no extra parser.
* Validated with a JSON Schema.
* Themes are data only: unlike CSS themes, they cannot run code or load external resources.

## Consequences

* A theme cannot add a layout or a behaviour that the components do not already have.
* Changing the format needs a new `schemaVersion`.
