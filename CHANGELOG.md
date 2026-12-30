# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-30

### Changed

- **Breaking: the channel containers are three-channel.**
  `PerChannel::by_channel` and `PerAxis::by_channel` widen from
  `[T; 2]` to `[T; 3]`, and `PerAxis::by_channel_side` from
  `[[T; 2]; 2]` to `[[T; 2]; 3]` (the sparse `PerAxisPart` mirrors
  widen likewise), so three-channel projections (Ternary) get their
  own theme layers instead of resolving the channel-agnostic `all`.
  Two-channel projections use only the first two slots; a channel
  with a single axis placement (a ternary rail) resolves side 0. In
  the YAML format the third channel spells `z` in both containers
  (`axis: { z: … }` takes no side keys; `panel: { grid: { major: { z: … } } }`),
  and the JSON schema admits it. Serialized themes written before
  the widening do not read back, since the arrays changed length.
- **Table `row_group` text is top-aligned by default**, in both
  `TableTheme::gt()` and `TableTheme::default()`. A rowspanned
  group-stub label now reads from the first row of its group (gt's
  `vertical-align: top`); a full-width group label spans a single row,
  where the alignment makes no difference.
- **The colorbar legend frame is no longer stroked by default.**
  `BarTheme::default()`'s frame keeps its unfilled interior but drops
  the outline, matching ggplot2's `guide_colorbar`.

## [0.2.2] - 2026-12-21

### Added

- **`serde` feature.** `Serialize` / `Deserialize` derives across
  the public theme tree — `Theme`, `ThemePart`, every sub-theme and
  `*Part` type, elements, cascades, the length / palette / font /
  filter vocabulary and the rich-text style sheet — so a theme
  round-trips through JSON or any other serde format.
  `Theme::rich_text` defaults to the standard sheet when absent, and
  `StyleDelta` fields are all optional. Requires zygos with its
  `serde` feature.

## [0.2.1] - 2026-12-14

### Added

- **New `filter` module.** The W3C Filter Effects vocabulary as pure
  styling data — every `fe*` primitive (blur, drop shadow, offset,
  flood, color matrix, component transfer, convolution, morphology,
  turbulence, displacement map, tile, image, blend, composite, and
  the two lighting primitives), the beyond-SVG glow effects
  (`DropShadowOnly`, spelling a zero offset as a `glow`, and
  `InnerGlow` for consumers with a known silhouette), the CSS color
  functions
  (`brightness`, `contrast`, `grayscale`, `hue-rotate`, `invert`,
  `opacity`, `saturate`, `sepia`), and `FilterGraph` with named
  `Reference` inputs. Spatial parameters are `Length`s and colors
  are `ThemeColor`s, resolved by the consumer at draw time; the
  vocabulary is deliberately richer than any renderer — consumers
  honor a subset and degrade the rest with a warning.
  `FilterPrimitive::Unknown` is the forward-compat slot: a reader
  carries what it cannot interpret, raw, and re-emits it untouched.
- **`filter` fields on the theme elements.** `TextElement`,
  `LineElement` and `RectElement` (and their parts, clear enums,
  cascades and merges) gain a `filter: Option<Filter>` field. In
  YAML, `filter` accepts a call form (`blur(4pt)`,
  `shadow(6pt, 10pt, 8pt, ink)`, the color functions), a named-key
  form (`drop-shadow: {dx, dy, std_dev, color}`, and the structured
  spellings for every primitive), and a graph form (a sequence of
  nodes with `in:` / `as:` wiring, or `{nodes: [...], out: name}`
  when the output is a named node), and resets with `filter: null`
  like any other element field.
- **Filters in the rich-text style vocabulary.** `StyleDelta` and
  `ResolvedStyle` gain a `filter` field — the same grammar as the
  element fields — applied to whatever the selector paints: a
  block's drawn box (background, border and text together, so a
  `code_block` or callout can carry a drop shadow) or an inline
  span's own glyph runs (a `.censored` class blurring its content).
  Span filters ask more of the renderer, so a consumer may honor
  block filters first and degrade span ones with a warning.
  `ResolvedStyle::for_inline` strips the field when a block seeds
  the inline cascade for its own content, so a block's filter never
  applies twice.

## [0.2.0] - 2026-12-10

### Changed

- **Breaking: `GeomTheme` collapses to four mark archetypes.** The
  theme now owns defaults for `point`, `line`, `polygon` and `text`
  only — not the consumer's geom inventory. Removed the per-geom
  entries (`segment`, `bspline`, `s9`, `catmull_rom`, `rect`,
  `ellipse`, `wedge`, the `ribbon_*` and `polygon_*` families) and
  the `text_fit` / `text_path` / `image` defaults wholesale, along
  with `ImageDefaults`, `ImageFit`, `TextFitDefaults`,
  `TextPathDefaults` and their parts, and the `DEFAULT_MIN_FONT_PT` /
  `DEFAULT_MAX_FONT_PT` / `DEFAULT_TEXT_PATH_ANCHOR_X` /
  `DEFAULT_IMAGE_OPACITY` constants (consumers keep those locally).
  `marker_outline_pt` moved into `PointDefaults`. `style::Sampling`
  is removed too — the theme's image defaults were the only thing
  naming it, and a consumer's image geom owns its own sampling
  vocabulary. `TextDefaults.weight` grows into `TextDefaults.font`, a
  full `FontSpec` (family chain, weight, width, style, OpenType
  `features`, variable-font `variations`) — the same vocabulary
  `TextElement` carries — so a theme can pin the text geom's complete
  font selection; in YAML, `plot.geom.text.weight` moves under
  `plot.geom.text.font`. In YAML, `plot.geom` accepts only the four
  archetype keys, with `marker_outline` nested under `point:`; the
  old keys are unknown-key load errors. A consumer maps each of its
  drawing primitives onto one archetype (a stroke-only spline reads
  `line`; a filled ribbon reads `polygon`) and keeps any
  finer-grained defaults of its own outside the theme.

### Added

- **Backdrop-dependent theme colours.** `ThemeColor::Contrast(a, b)`
  resolves to whichever of `a` / `b` contrasts more strongly with the
  background it is resolved against — the larger absolute Oklab
  lightness difference wins — so text can stay legible across a scaled
  background that ranges from light to dark. Elements that know their
  own backdrop supply it through the new `ThemeColor::resolve_against`;
  `resolve` measures against the palette's `paper`, as before.
  `ThemeColor::needs_background` reports whether a colour tree contains
  a `Contrast`. The YAML color grammar gains `contrast(a, b)`, and the
  default text colours — the root text element's concrete default, the
  text geom's `fill`, and the default `TableTheme`'s text colours —
  are now `contrast(ink, paper)` instead of plain `ink`, unchanged on
  a paper backdrop but flipping to paper over a dark fill.
- **New `brand` feature.** `Brand::from_yaml_str` / `from_yaml_file` parse
  a `_brand.yml` document, and `theme()` / `theme_dark()` /
  `theme_part(mode)` synthesise a theme from it. Brand colors become
  palette anchors and named colors; `typography` lands on the root
  text element, the heading slots, and the rich-text code / link
  selectors. The `typography.fonts` source list is parsed and exposed
  as `Brand::fonts` for consumers to register faces.

## [0.1.0] - 2026-12-10

Initial release. The styling vocabulary (`Length` / `Margin`,
`Palette` / `ThemeColor`, alignment and font-description types), the
concrete `TextStyle`, the rich-text style sheets, the full theme tree
(`Theme` / `ThemePart`, elements, cascades, plot and table sub-themes,
built-in ggplot2-style variants), and — behind the `yaml` feature —
the hand-authorable YAML theme loader / exporter. Extracted from
hephaestus, which re-exports this crate as `hephaestus::plot::theme`.
