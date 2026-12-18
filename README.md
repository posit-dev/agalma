# agalma

Theming for data visualization: the styling vocabulary themes are expressed in, and the theme tree itself — palettes, element cascades, built-in variants, and a hand-authorable YAML format — as plain data types with no rendering behind them.

`agalma` defines *what a theme is*: a semantic color palette, text / line / rect elements with per-field inheritance, chrome slots for axes, legends, strips and tables, and per-geom default styles. A plotting or rendering layer resolves a theme against its own draw calls. The crate is a leaf — `std` + [`zygos`](https://crates.io/crates/zygos) + `kurbo`, with `serde_yaml` behind the one feature — and compiles to `wasm32` on rustc 1.86.

## Surface

- **`style`** — the shared vocabulary: `Length` / `Margin` (absolute pt, parent-relative, or root-anchored measurements, ggplot2's `rel()`), `Palette` / `ThemeColor` (paper / ink / accent anchors, named colors, mixes and alpha), `HAlign` / `VAlign`, font-description types, and the named linetype constructors.
- **`text`** — `TextStyle` / `LineHeight`: the concrete, resolved description of a run of text a shaper consumes.
- **`rich`** — the styling half of markdown-flavoured text: `StyleDelta` overlays, `RichTextStyleSheet` selector maps, and their length specs. Parsing and shaping live in the consumer.
- **`theme`** — the theme tree: `Theme` / `ThemePart` (the sparse override mirror), `Element<T>` (`Inherit` / `Blank` / `Set`), the three element types, cascade containers (`PerChannel`, `Sided`, `Alternating`, `PerAxis`), `AxisTheme`, `LegendTheme`, `PlotTheme`, `TableTheme`, per-geom defaults, and the built-in variants mirroring ggplot2's `theme_gray` / `theme_dark` / `theme_minimal` / `theme_classic` / `theme_bw` / `theme_void`.

## The cascade, briefly

Every chrome field resolves by walking most-specific → least-specific and stopping at the first concrete value, per field: a per-plot `ThemePart` override, the most specific container slot, `Element::Set` (with `Blank` short-circuiting to "hidden"), per-field `Option` merging, the theme's root elements, and finally a per-type concrete-defaults safety net. Because every layer is sparse and palette-relative, one theme expresses both "thicker ticks everywhere" and "hide just the bottom-axis title", and `Theme::invert()` flips a light theme to dark by swapping two palette anchors.

## Features

| Feature | Effect |
|---|---|
| `yaml` | The hand-authorable YAML theme loader and exporter: `extends` chains, palette merges with self-reference substitution, subtree `blank` expansion, color / length / margin micro-grammars, canonical-order export, and a `ThemeRegistry` for drop-in theme folders. Adds `serde_yaml`. |

## Documentation

- [Theme YAML reference](docs/theme-yaml-reference.md) — the full user-facing documentation for the theme file format.
- [Theme YAML design document](docs/theme-yaml.md) — the format's design rationale, including the default theme serialized in full.
- [Editor integration](docs/theme-yaml-reference.md#editor-integration) — linting, hover and autocomplete for theme files in any editor embedding yaml-language-server, via the generated [JSON Schema](schema/theme-yaml.schema.json) (`yaml::theme_schema_json`).

## Consumers

Built for [hephaestus](https://github.com/posit-dev/hephaestus), a 2D scene renderer for data visualization, which re-exports this crate as `hephaestus::plot::theme`. The theme tree and YAML format are renderer-agnostic by construction — other plotting stacks can consume them without pulling in a renderer.

## License

MIT — see [LICENSE.md](LICENSE.md).
