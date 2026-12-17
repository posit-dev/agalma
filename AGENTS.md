# AGENTS.md

Theming for data visualization, as plain data types. Sibling crate of
`zygos` (scale primitives) and `hephaestus` (the renderer this crate's
theme tree was extracted from — the sibling checkout is for developing
the two together). `hephaestus::plot::theme` is a re-export shim over
`agalma::theme`, so consumers' import paths are unchanged.

## Module map

- **`src/font.rs`** — the font-description vocabulary shared by the
  text layer and the theme's sparse `FontSpec`: `FontFamilyEntry` /
  `GenericFamilyKind` (fallback-chain entries), `FontWeight`,
  `FontWidth`, `FontStyle`, `FontFeature` and `FontVariation`.
- **`src/length.rs`** — measurements: `Length` / `Margin<L = Length>` /
  `MarginPart` (absolute, parent-relative, and root-anchored),
  `LengthAnchor` / `LengthAnchors` (the root context; `from_theme`
  lives in `theme/root.rs`), `pt` / `rel`, and the `DEFAULT_*`
  bottom-of-cascade constants.
- **`src/palette.rs`** — `Palette` / `PalettePart` / `ThemeColor`
  (semantic color anchors, the named-color map, and references into
  them), plus the zygos `Color` / `ColorSpace` / `lerp_color`
  re-export.
- **`src/style.rs`** — `HAlign` / `VAlign` and the named linetype
  constructors over the re-exported `LinetypeStep`.
- **`src/filter.rs`** — the filter-effect vocabulary: the W3C Filter
  Effects set (every fe\* primitive, the CSS color functions, and
  `FilterGraph` with named `Reference` inputs) as pure styling data,
  deliberately richer than any renderer — consumers honor a subset and
  degrade the rest. Spatial parameters are `Length`s, colors are
  `ThemeColor`s. Heavy payloads (`ColorMatrix`'s matrix,
  `ComponentTransfer`'s channels) are boxed so the enum — carried on
  every theme element — stays small. `FilterPrimitive::Unknown` is the
  forward-compat slot: a serialization reader carries what it cannot
  interpret, raw, and re-emits it untouched.
- **Crate root** re-exports only the core vocabulary (`Length`,
  `Margin`, `MarginPart`, `LengthAnchor`, `LengthAnchors`, `pt`, `rel`,
  `Palette`, `PalettePart`, `ThemeColor`, `HAlign`, `VAlign`);
  everything else is namespaced by module.
- **`src/text.rs`** — `TextStyle` / `LineHeight`: the concrete,
  shaper-facing description of a text run, as plain data; and
  `FontRequest`, the dense CSS-shaped record of the face a run asked
  for, carried beside the resolved face for backends that name fonts.
- **`src/rich/`** — the styling half of rich (markdown-flavoured)
  text: `StyleDelta` / `ResolvedStyle` / `Direction` (`style.rs`),
  `RichTextStyleSheet` / `RichTextSheetPart` and the default selector
  table (`sheet.rs`), and the `LengthSpec` / `RichMargin`
  (`Margin<LengthSpec>`) length specs (`length.rs`). Parsing,
  reducing, shaping and drawing stay in the consumer's text layer
  (hephaestus's `text::rich` shapes against these types).
- **`src/theme/`** — the theme tree: `Element<T>` + the three element
  types (`element.rs`), the sparse theme-side `FontSpec` (`font.rs`),
  cascade containers (`cascade.rs`), `AxisTheme` / `PerAxis`
  (`axis.rs`), `LegendTheme` (`legend.rs`), the four mark-archetype
  defaults (`geom.rs`), `PlotTheme` (`plot.rs`), `TableTheme` plus
  `TableCellKind` (`table.rs`), the top-level `Theme` / `ThemePart`
  (`root.rs`), built-in variants (`builtin.rs`), and `walk.rs`, the
  color walk a theme format validates named-color references against.
  `TableCellKind` lives here because the table theme maps cell kinds
  to rule regions; hephaestus layers pick reporting onto it via an
  extension trait (`plot::table::TableCellKindPick`), the one
  deliberate seam the extraction leaves.
- **`src/brand.rs`** (`brand` feature) — synthesising a `Theme` from a
  `_brand.yml` document: `Brand::from_yaml_str` / `from_yaml_file`,
  `theme()` / `theme_dark()` over `Theme::default()`, and
  `theme_part(mode)` for the sparse mapping. Brand colors become
  palette anchors (`background` → paper, `foreground` → ink,
  `accent`/`primary` → accent) plus `named` entries, so the default
  named ramp re-resolves; `typography.base` lands on root `text`,
  `headings` on `title` / `subtitle`, and `monospace*` / `link` on
  the rich-text `code` / `code_block` / `link` selectors. The
  `typography.fonts` source list parses to `Brand::fonts`
  (`BrandFont` / `BrandFontSource` / `FontDisplay`) for consumers to
  register faces. File discovery is the consumer's concern.
- **`src/yaml/`** (`yaml` feature) — the hand-authorable YAML theme
  loader and exporter. `mod.rs` holds the entry points (`load_theme` /
  `load_theme_part` for source strings, `ThemeLoader` for files,
  resolvers and metadata), `extends` chains, the kind rule and
  document metadata. Section parsers mirror `src/theme/`: `palette.rs`
  (plus post-merge named-color validation), `element.rs`, `axis.rs`
  (the `PerAxis` cascade and the `PerChannel` / `Sided` containers),
  `plot.rs` (plot + panel), `legend.rs` (legend, variants, strips),
  `geom.rs`, `table.rs`, `rich.rs` — each with its subtree's `blank`
  expanders. The color / length / margin / linetype micro-grammars
  live in `scalar.rs` (CSS color keywords from the crate-root
  `css.rs`); `words.rs` holds the one keyword table per enum that the
  parser looks up and the exporter reverse-looks-up. Canonical-order
  export lives in `export/`, split on the same boundaries around an
  `Emitter` (buffer + full / diff mode); `ThemeSearchPath` /
  `ThemeRegistry` plus the process-global default path
  (`add_theme_dir` / `scan_global` / `export_theme_dir`) in
  `registry.rs`. Format spec in
  `docs/theme-yaml.md`; adds
  `serde_yaml`, the one non-hand-rolled parser dependency.

## Conventions

- **Leaf-crate convention**, like zygos: depends only on `std`,
  `zygos` (color types, `LinetypeStep`, `Locale`) and `kurbo`
  (`Cap` / `Join`). It cannot name anything in hephaestus — the crate
  boundary enforces the layering.
- No rendering, no shaping; I/O only in the opt-in `yaml` feature's
  file loaders (`ThemeLoader::file`, path `extends`) and
  `ThemeRegistry`. Resolution helpers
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
