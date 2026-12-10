//! Cross-module theme tests: `ThemePart` merges that span sub-themes,
//! built-in variant checks, and whole-theme behaviors like `invert`.

#![cfg(test)]

use super::*;
use zygos::color::rgb;

#[test]
fn theme_invert_swaps_paper_and_ink() {
    let t = Theme::default();
    let paper = t.palette.paper;
    let ink = t.palette.ink;
    let inv = t.invert();
    assert_eq!(inv.palette.paper, ink);
    assert_eq!(inv.palette.ink, paper);
}

#[test]
fn palette_part_merges_additively_over_the_base() {
    let base = Theme::default();
    let part = ThemePart {
        palette: Some(PalettePart {
            accent: Some(rgb(0.9, 0.1, 0.2)),
            named: [
                // Insert a new entry.
                (
                    "brand".to_string(),
                    Some(ThemeColor::Fixed(rgb(0.1, 0.2, 0.3))),
                ),
                // Replace a ramp level.
                (
                    "panel".to_string(),
                    Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.3)),
                ),
                // Remove a ramp level.
                ("strip".to_string(), None),
            ]
            .into_iter()
            .collect(),
            ..PalettePart::default()
        }),
        ..ThemePart::default()
    };

    let merged = base.merge(&part);
    // Anchors merge individually: accent moved, paper and ink did not.
    assert_eq!(merged.palette.accent, rgb(0.9, 0.1, 0.2));
    assert_eq!(merged.palette.paper, base.palette.paper);
    assert_eq!(merged.palette.ink, base.palette.ink);
    // Named entries merge per entry: inserted, replaced, removed.
    assert_eq!(
        ThemeColor::named("brand").resolve(&merged.palette),
        rgb(0.1, 0.2, 0.3)
    );
    assert_eq!(
        ThemeColor::named("panel").resolve(&merged.palette),
        ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.3).resolve(&merged.palette)
    );
    assert!(!merged.palette.named.contains_key("strip"));
    // Untouched entries survive — the ramp was not restated.
    assert!(merged.palette.named.contains_key("tick"));
    // A removed name falls back to ink at resolve time.
    assert_eq!(
        ThemeColor::named("strip").resolve(&merged.palette),
        merged.palette.ink
    );
}

#[test]
fn theme_part_margin_merges_per_side_over_the_root() {
    let base = Theme {
        margin: Margin::all(Length::Abs(10.0)),
        ..Theme::default()
    };
    let part = ThemePart {
        margin: Some(MarginPart {
            top: Some(Length::Abs(2.0)),
            ..MarginPart::default()
        }),
        ..ThemePart::default()
    };
    let merged = base.merge(&part);
    assert_eq!(
        merged.margin,
        Margin::new(
            Length::Abs(2.0),
            Length::Abs(10.0),
            Length::Abs(10.0),
            Length::Abs(10.0),
        )
    );
}

#[test]
fn theme_part_merge_replaces_set_fields() {
    let base = Theme::default();
    let part = ThemePart {
        plot: Some(crate::theme::PlotThemePart {
            legend_spacing: Some(Length::Abs(20.0)),
            ..crate::theme::PlotThemePart::default()
        }),
        ..ThemePart::default()
    };

    let merged = base.merge(&part);
    assert_eq!(merged.plot.legend_spacing, Length::Abs(20.0));
    // Other fields untouched.
    assert_eq!(merged.palette, base.palette);
}

#[test]
fn theme_part_merge_replaces_table_fields() {
    let base = Theme::default();
    let part = ThemePart {
        table: Some(crate::theme::TableThemePart {
            spanner_gap: Some(Length::Abs(12.0)),
            ..crate::theme::TableThemePart::default()
        }),
        ..ThemePart::default()
    };

    let merged = base.merge(&part);
    assert_eq!(merged.table.spanner_gap, Length::Abs(12.0));
    // Other table fields untouched.
    assert_eq!(merged.table.rules, base.table.rules);
    assert_eq!(merged.table.cell_padding, base.table.cell_padding);
}

#[test]
fn theme_part_merges_legend_variants_additively() {
    let base = Theme::default().with_legend_variant("a", LegendTheme::default());
    let mut variants = std::collections::HashMap::new();
    variants.insert(
        "b".to_string(),
        Some(crate::theme::LegendThemePart::default()),
    );
    let part = ThemePart {
        plot: Some(crate::theme::PlotThemePart {
            legend_variants: variants,
            ..crate::theme::PlotThemePart::default()
        }),
        ..ThemePart::default()
    };

    let merged = base.merge(&part);
    assert!(merged.plot.legend_variants.contains_key("a"));
    assert!(merged.plot.legend_variants.contains_key("b"));
}

#[test]
fn bw_table_rules_halve_and_recolor() {
    use crate::theme::{FrameSide, InteriorOrientation, RulePosition, RuleRegion};

    let theme = Theme::bw();
    let interior = theme
        .table
        .resolved_rule(
            RulePosition::Interior(RuleRegion::Body, InteriorOrientation::Horizontal),
            &theme,
        )
        .expect("bw draws a body interior rule");
    assert_eq!(interior.linewidth_pt, Length::Abs(0.25));
    assert_eq!(interior.color, ThemeColor::named("tick"));

    // The default body frame is sideless, and bw keeps it so: no rule
    // closes the body box. (Only classic() sets one, its top and
    // bottom.)
    let frame = theme
        .table
        .resolved_rule(
            RulePosition::Frame(RuleRegion::Body, FrameSide::Bottom),
            &theme,
        )
        .expect("the body frame resolves");
    assert_eq!(frame.linewidth_pt, Length::Abs(0.0));

    // The spanner underline joins the other rules' color and width.
    let spanner = theme
        .table
        .resolved_cell(crate::theme::TableCellKind::Spanner, 0, &theme)
        .background
        .expect("bw draws a spanner underline");
    assert_eq!(
        spanner.border_widths_pt.as_ref().map(|w| w[2]),
        Some(Some(Length::Abs(0.75)))
    );
    assert_eq!(spanner.color, Some(ThemeColor::named("tick")));
}
