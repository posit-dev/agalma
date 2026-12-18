//! Tests for the generated JSON Schema (`yaml` feature): the
//! committed `schema/theme-yaml.schema.json` stays in step with the
//! generator, and the documents the crate ships load clean against
//! it — so a format change without a schema regeneration fails CI
//! rather than silently drifting.
#![cfg(feature = "yaml")]

use agalma::theme::Theme;
use agalma::yaml::{export_theme, theme_schema_json};
use jsonschema::Validator;

/// The committed schema, compiled.
fn committed_schema() -> Validator {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../schema/theme-yaml.schema.json")).unwrap();
    jsonschema::validator_for(&schema).unwrap()
}

/// `schema/theme-yaml.schema.json` matches what the generator emits.
/// Regenerate with:
///
/// ```sh
/// cargo run --example theme_schema --features yaml > schema/theme-yaml.schema.json
/// ```
#[test]
fn schema_file_is_current() {
    assert_eq!(
        theme_schema_json(),
        include_str!("../schema/theme-yaml.schema.json"),
        "the committed schema is stale — regenerate with \
         `cargo run --example theme_schema --features yaml > schema/theme-yaml.schema.json`"
    );
}

/// One YAML document, validated against the committed schema.
fn assert_valid(yaml: &str, what: &str) {
    let validator = committed_schema();
    let yaml_value: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
    let instance = serde_json::to_value(&yaml_value).unwrap();
    if let Err(error) = validator.validate(&instance) {
        panic!("{what} failed schema validation: {error}");
    }
}

/// One YAML document that the schema must reject.
fn assert_invalid(yaml: &str, what: &str) {
    let validator = committed_schema();
    let yaml_value: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
    let instance = serde_json::to_value(&yaml_value).unwrap();
    assert!(
        validator.validate(&instance).is_err(),
        "{what} should fail validation: {yaml}"
    );
}

/// The serialized default theme — the largest document the exporter
/// produces — validates against the schema.
#[test]
fn default_theme_export_is_schema_valid() {
    assert_valid(&export_theme(&Theme::default()), "the default theme export");
}

/// The spec's worked example — `extends`, palette additions, slot
/// blanking, per-axis nesting, geom defaults and a table rule —
/// validates against the schema.
#[test]
fn worked_example_is_schema_valid() {
    assert_valid(
        r##"
extends: minimal

palette:
  accent: "#d55e00"
  named:
    brand: "#e53e3e"
    grid: mix(paper, ink, 0.08)

text:
  font: { family: "Source Sans 3" }
  size: 10pt

title:
  font: { weight: 700 }
  size: 1.4x

plot:
  panel:
    grid:
      major:
        x: blank
  axis:
    x:
      bottom: { title: blank }
  legend:
    title: { font: { weight: 600 } }
  geom:
    point: { stroke: accent, size: 2.5 }
    line: { width: 1.5pt }

table:
  rules:
    body:
      frame:
        sides:
          bottom: { width: 1.5pt, color: ink }
"##,
        "the spec's worked example",
    );
}

/// The `table` section's shapes: cell themes, the heading and
/// alternating cascades, rule regions, and the `blank` / `null`
/// spellings on each.
#[test]
fn table_section_shapes_are_schema_valid() {
    assert_valid(
        r##"
table:
  title: { size: 1.2x, font: { weight: bold } }
  footnote: blank
  heading:
    all:
      background: { fill: panel }
      text: { font: { weight: 600 } }
    column_label:
      padding: [3pt, 4pt]
  body:
    all:
      text: { size: 0.8x, align: start }
    even:
      background: { fill: "mix(panel, ink, 0.03)" }
      padding: null
  columns:
    odd: blank
  stub:
    text: { font: { style: italic } }
  summary:
    blank: true
  rules:
    all:
      horizontal: { width: 0.5pt, color: "mix(panel, ink, 0.2)" }
    body:
      frame:
        color: ink
        sides:
          bottom: { width: 1.5pt }
          top: blank
    footer:
      frame: blank
    row_group: blank
  cell_padding: [6pt, 3.75pt]
  halign: start
  spanner_gap: 6pt
"##,
        "a table section exercising every container",
    );
}

/// The `rich_text` section's shapes: the base choice, reserved and
/// custom selectors, glyph- and block-level fields, rich lengths, and
/// the `none` removal spelling.
#[test]
fn rich_text_section_shapes_are_schema_valid() {
    assert_valid(
        r##"
rich_text:
  base: default
  selectors:
    base:
      family: "Source Serif 4"
      size: 11pt
      lineheight: 1.3
    strong: { weight: 800 }
    code:
      family: "JetBrains Mono"
      background: panel
      padding: [0.1em, 0.3em]
      border_radius: 2pt
      border_width: [0, 0, inherit, 0]
    h1:
      size: 1.6rem
      margin: { top: 1rem, bottom: 0.5rem }
      features: { smcp: true, tnum: 1 }
      skip_inherit: [size]
    list:
      bullet: ["•", "◦", "▪"]
      indent: 1.5em
      hanging: 1em
    link:
      color: accent
      underline: true
      text_direction: ltr
    .warning:
      color: "#b91c1c"
      background: "mix(paper, #b91c1c, 0.06)"
      border_type: dashed
    "#hero": { size: 2rem }
    h6: none
"##,
        "a rich_text section exercising every field kind",
    );
}

/// The `scales` section's shapes: all six kinds, anchored lengths,
/// step-list linetypes, and the `null` clearing spelling.
#[test]
fn scales_section_shapes_are_schema_valid() {
    assert_valid(
        r##"
scales:
  color:
    discrete: [accent, panel, "mix(paper, ink, 0.4)"]
    continuous: ["#440154", "#21918c", "#fde725"]
  shape:
    discrete: [circle, square, triangle]
  linetype:
    discrete: [solid, dashed, [6, 2, 1, 2]]
  alpha:
    discrete: [0.4, 1]
  size:
    discrete: [1pt, 0.2 * text.size, 0.5 * text.size]
  linewidth:
    continuous: [0.5 * line.width, 2 * line.width]
    discrete: null
"##,
        "a scales section exercising every kind",
    );
}

/// The `filter` grammar's shapes: the call form, named-key
/// primitives with their parameter maps and lists, and both graph
/// spellings — on element fields, which are where filters live.
#[test]
fn filter_shapes_are_schema_valid() {
    assert_valid(
        r##"
title:
  filter: "shadow(6pt, 10pt, 8pt, ink)"
subtitle:
  filter: "grayscale(0.8)"
caption:
  filter: { drop-shadow: { dx: 6pt, dy: 10pt, std_dev: 8pt, color: ink } }
background:
  filter: { blur: 4pt }
plot:
  panel:
    border:
      filter: { shadow: [6pt, 10pt, 8pt, ink] }
  legend:
    background:
      filter:
        - blur: 4pt
          in: source-alpha
          as: blurred
        - composite: { operator: over, in2: blurred }
          in: source-graphic
    key:
      frame:
        filter: { composite: { operator: arithmetic, k: [0, 1, 1, 0] } }
  strip:
    background:
      all:
        filter:
          nodes:
            - turbulence: { kind: fractal-noise, base_frequency: [0.1, 0.2], num_octaves: 3 }
            - displacement-map: { in2: source-graphic, scale: 10, x-channel: r, y-channel: g }
          out: warped
table:
  heading:
    all:
      background:
        filter: { convolve-matrix: { order: [3, 3], kernel: [1, 1, 1, 1, 1, 1, 1, 1, 1] } }
    spanner:
      background:
        filter: { component-transfer: { r: identity, b: { linear: [2, 0.1] }, a: { gamma: [1, 2.2, 0] } } }
    column_label:
      background:
        filter: { color-matrix: [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0] }
    stub_head:
      background:
        filter: { diffuse-lighting: { surface_scale: 2, light: { point: [100, 100, 50] } } }
  body:
    all:
      background:
        filter: { specular-lighting: { light: { spot: { x: 1, y: 2, z: 3 } } } }
    odd:
      background:
        filter: { blend: { mode: multiply, in2: source-graphic } }
    even:
      background:
        filter: { morphology: { operator: dilate, radius: 2pt } }
  stub:
    background:
      filter: { inner-glow: { width: 2pt, std_dev: 4pt, color: accent } }
  summary:
    background:
      filter: { unknown: { tag: 42, payload: [0, 1, 2, 255] } }
"##,
        "filters in all three spellings",
    );
}

/// Malformed filters are caught by the schema, not just the loader.
#[test]
fn invalid_filters_are_schema_invalid() {
    for (yaml, what) in [
        ("title: { filter: { sparkle: 4 } }", "an unknown primitive"),
        (
            "title: { filter: { glow: { color: ink } } }",
            "a glow missing its required std_dev",
        ),
        (
            "title: { filter: { blur: 4pt, offset: {} } }",
            "two primitives in one named-key map",
        ),
        (
            "title: { filter: { color-matrix: [1, 0, 0] } }",
            "a short color-matrix",
        ),
        ("title: { filter: 'blor(4pt)' }", "a misspelled call name"),
    ] {
        assert_invalid(yaml, what);
    }
}

/// Malformed documents elsewhere in the format are caught by the
/// schema too: unknown keys (the closed maps), misspelled enum words,
/// out-of-range values, and the structural rules (`null` where it is
/// not a reset spelling, shorthand arity).
#[test]
fn invalid_documents_are_schema_invalid() {
    for (yaml, what) in [
        // The root document.
        ("fonts: {}", "an unknown root key"),
        ("api_version: theme/2.0", "a newer format version"),
        // Elements and their slots.
        ("text: { colour: red }", "an unknown text-element key"),
        ("text: { align: middle }", "a bad align word"),
        ("line: { cap: pointy }", "a bad cap word"),
        ("title: null", "null on an element slot"),
        ("rect: { sides: { middle: {} } }", "an unknown border side"),
        (
            "rect: { sides: { width: [1, 1, 1, 1, 1] } }",
            "a five-entry per-side shorthand",
        ),
        ("margin: [1, 2, 3, 4, 5]", "a five-entry margin"),
        (
            "text: { font: { weight: 5000 } }",
            "a weight past the 1–1000 range",
        ),
        ("text: { font: { style: obliq } }", "a bad font-style word"),
        ("line: { linetype: doted }", "a bad linetype word"),
        // The palette.
        ("palette: { canvas: red }", "an unknown palette anchor"),
        (
            "palette: { named: { brand: 5 } }",
            "a non-color named entry",
        ),
        // The plot section.
        ("plot: { pannel: {} }", "an unknown plot key"),
        ("plot: { axis: { z: {} } }", "an unknown axis channel"),
        (
            "plot: { legend: { direction: diagonal } }",
            "a bad legend direction",
        ),
        (
            "plot: { legend_variants: { compact: null } }",
            "null on a legend variant (`none` removes)",
        ),
        (
            "plot: { geom: { point: { size: 1.2x } } }",
            "a relative length where pt is required",
        ),
        // The table section.
        ("table: { rules: { mid: {} } }", "an unknown rule region"),
        (
            "table: { body: { sometimes: {} } }",
            "an unknown alternating layer",
        ),
        // The rich-text sheet.
        ("rich_text: { base: halfway }", "a bad sheet base"),
        (
            "rich_text: { selectors: { strong: { wheight: 700 } } }",
            "an unknown selector field",
        ),
        (
            "rich_text: { selectors: { h1: { skip_inherit: [sizes] } } }",
            "a bad skip_inherit field",
        ),
        // The scales section.
        ("scales: { colour: {} }", "an unknown scale kind"),
        ("scales: { alpha: { discrete: [1.5] } }", "an alpha past 1"),
    ] {
        assert_invalid(yaml, what);
    }
}

/// The fixture theme round-trips through the schema too.
#[test]
fn default_theme_fixture_is_schema_valid() {
    assert_valid(
        include_str!("fixtures/theme_default.yaml"),
        "tests/fixtures/theme_default.yaml",
    );
}
