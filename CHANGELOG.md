# Changelog

## Unreleased

- Backdrop-dependent theme colours: `ThemeColor::Contrast(a, b)`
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
- New `brand` feature: `Brand::from_yaml_str` / `from_yaml_file` parse
  a `_brand.yml` document, and `theme()` / `theme_dark()` /
  `theme_part(mode)` synthesise a theme from it. Brand colors become
  palette anchors and named colors; `typography` lands on the root
  text element, the heading slots, and the rich-text code / link
  selectors. The `typography.fonts` source list is parsed and exposed
  as `Brand::fonts` for consumers to register faces.

## 0.1.0

Initial release. The styling vocabulary (`Length` / `Margin`,
`Palette` / `ThemeColor`, alignment and font-description types), the
concrete `TextStyle`, the rich-text style sheets, the full theme tree
(`Theme` / `ThemePart`, elements, cascades, plot and table sub-themes,
built-in ggplot2-style variants), and — behind the `yaml` feature —
the hand-authorable YAML theme loader / exporter. Extracted from
hephaestus, which re-exports this crate as `hephaestus::plot::theme`.
