# AGENTS.md

Theming for data visualization, as plain data types. Sibling crate of
`zygos` (scale primitives) and `hephaestus` (the renderer this crate's
theme tree was extracted from — the sibling checkout is for developing
the two together). `hephaestus::plot::theme` is a re-export shim over
`agalma::theme`, so consumers' import paths are unchanged.

## Module map

- **`src/style.rs`** — the styling vocabulary: `Length` / `Margin` /
  `MarginPart` (absolute, parent-relative, and root-anchored
  measurements, `LengthAnchor` / `LengthAnchors` carrying the root
  context), `Palette` / `PalettePart` / `ThemeColor` (semantic color
  anchors and references into them), `HAlign` / `VAlign`, the
  font-description types (`FontSpec` and friends), and `Sampling`
  (image sampling mode — here rather than in zygos because the theme's
  image defaults name it).
- **`src/text.rs`** — `TextStyle` / `LineHeight`: the concrete,
  shaper-facing description of a text run, as plain data.
- **`src/rich/`** — the styling half of rich (markdown-flavoured)
  text: `StyleDelta` / `ResolvedStyle` / `RichTextStyleSheet` /
  `RichTextSheetPart` (`style.rs`) and the `LengthSpec` / `RichMargin`
  length specs (`length.rs`). Parsing, reducing, shaping and drawing
  stay in the consumer's text layer (hephaestus's `text::rich` shapes
  against these types).
- **`src/theme/`** — the theme tree: `Element<T>` + the three element
  types (`element.rs`), the sparse theme-side `FontSpec` (`font.rs`),
  cascade containers (`cascade.rs`), `AxisTheme` / `PerAxis`
  (`axis.rs`), `LegendTheme` (`legend.rs`), per-geom defaults plus
  `ImageFit` (`geom.rs`), `PlotTheme` (`plot.rs`), `TableTheme` plus
  `TableCellKind` (`table.rs`), the top-level `Theme` / `ThemePart`
  (`theme.rs`), built-in variants (`builtin.rs`), and `walk.rs`, the
  color walk a theme format validates named-color references against.
  `TableCellKind` lives here because the table theme maps cell kinds
  to rule regions; hephaestus layers pick reporting onto it via an
  extension trait (`plot::table::TableCellKindPick`), the one
  deliberate seam the extraction leaves.
- **`src/yaml/`** (`yaml` feature) — the hand-authorable YAML theme
  loader and exporter: `extends` chains, subtree `blank` expansion,
  the color / length / margin / linetype micro-grammars
  (`scalar.rs`), canonical-order export (`export.rs`), and
  `ThemeRegistry` (`registry.rs`). Format spec lives with the
  consuming renderer's docs (`hephaestus/docs/theme-yaml.md`); adds
  `serde_yaml`, the one non-hand-rolled parser dependency.

## Conventions

- **Leaf-crate convention**, like zygos: depends only on `std`,
  `zygos` (color types, `LinetypeStep`, `Locale`) and `kurbo`
  (`Cap` / `Join`). It cannot name anything in hephaestus — the crate
  boundary enforces the layering.
- No rendering, no shaping, no I/O. Resolution helpers
  (`Length::resolve`, `ThemeColor::resolve`, the theme cascades) are
  pure functions of their arguments.
- **All theme constants live here** — the `DEFAULT_*` values, the
  `*_concrete_defaults()` safety nets, `HALF_LINE_PT`. Consumers style
  from a resolved theme; a styling constant in a consumer crate is a
  bug.
- Finish every code-change task with `cargo fmt` and a clean
  `cargo clippy --all-features --all-targets -- -D warnings`.
- Comment style follows hephaestus: every `pub fn` gets a doc comment,
  purpose not implementation, no backwards-facing language.
