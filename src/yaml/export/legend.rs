//! The legend and strip subtrees: `plot.legend` (the theme's own
//! legend plus the plot-level `spacing` / `gap`), the named
//! `plot.legend_variants` with their removals, and `plot.strip`.

use super::axis::{emit_axis_theme, emit_sided};
use super::element::{emit_rect_element, emit_slot, emit_text_element};
use super::scalar::{fmt_length, fmt_margin, opt, yaml_str};
use super::{Emitter, Empty};
use crate::theme::plot::PlotTheme;
use crate::theme::LegendTheme;
use crate::yaml::words;

/// A `LegendTheme`'s entries (shared by the theme's legend and the
/// named variants). `spacing` / `gap` belong to the plot sub-theme
/// and emit only for the theme's own legend.
fn emit_legend_fields(w: &mut Emitter, legend: &LegendTheme, base: &LegendTheme) {
    emit_slot(
        w,
        "background",
        &legend.background,
        &base.background,
        emit_rect_element,
    );
    emit_slot(w, "title", &legend.title, &base.title, emit_text_element);
    if w.differs(&legend.margin, &base.margin) {
        w.scalar("margin", &fmt_margin(legend.margin));
    }
    if w.differs(&legend.padding, &base.padding) {
        w.scalar("padding", &fmt_margin(legend.padding));
    }
    if w.differs(&legend.direction, &base.direction) {
        w.scalar(
            "direction",
            words::word(words::DIRECTION_WORDS, &legend.direction),
        );
    }
    if w.differs(&legend.axis, &base.axis) {
        let opened = w.open_map("axis");
        emit_axis_theme(w, &legend.axis, &base.axis);
        w.close_map("axis", opened, Empty::Emit);
    }
    if w.differs(&legend.key, &base.key) {
        let opened = w.open_map("key");
        emit_slot(
            w,
            "frame",
            &legend.key.frame,
            &base.key.frame,
            emit_rect_element,
        );
        if w.differs(&legend.key.width, &base.key.width) {
            w.scalar("width", &opt(&legend.key.width, |l| fmt_length(*l)));
        }
        if w.differs(&legend.key.height, &base.key.height) {
            w.scalar("height", &opt(&legend.key.height, |l| fmt_length(*l)));
        }
        if w.differs(&legend.key.spacing, &base.key.spacing) {
            w.scalar("spacing", &fmt_length(legend.key.spacing));
        }
        w.close_map("key", opened, Empty::Emit);
    }
    if w.differs(&legend.bar, &base.bar) {
        let opened = w.open_map("bar");
        if w.differs(&legend.bar.length, &base.bar.length) {
            w.scalar("length", &opt(&legend.bar.length, |l| fmt_length(*l)));
        }
        if w.differs(&legend.bar.width, &base.bar.width) {
            w.scalar("width", &opt(&legend.bar.width, |l| fmt_length(*l)));
        }
        emit_slot(
            w,
            "frame",
            &legend.bar.frame,
            &base.bar.frame,
            emit_rect_element,
        );
        w.close_map("bar", opened, Empty::Emit);
    }
}

/// The `plot.legend` map: the theme's own legend, plus the plot-level
/// `spacing` / `gap` between legends and from the panel.
pub(super) fn emit_legend(w: &mut Emitter, plot: &PlotTheme, b: &PlotTheme) {
    let legend_differs = w.full()
        || plot.legend != b.legend
        || plot.legend_spacing != b.legend_spacing
        || plot.legend_gap != b.legend_gap;
    if legend_differs {
        let opened = w.open_map("legend");
        emit_legend_fields(w, &plot.legend, &b.legend);
        if w.differs(&plot.legend_spacing, &b.legend_spacing) {
            w.scalar("spacing", &fmt_length(plot.legend_spacing));
        }
        if w.differs(&plot.legend_gap, &b.legend_gap) {
            w.scalar("gap", &fmt_length(plot.legend_gap));
        }
        w.close_map("legend", opened, Empty::Emit);
    }
}

/// The `plot.legend_variants` map: each named legend diffed against
/// the base's variant of the same name (spelled whole when the base
/// has none).
pub(super) fn emit_legend_variants(w: &mut Emitter, plot: &PlotTheme, b: &PlotTheme) {
    // A diff also spells removals: a variant the base holds and
    // the theme does not exports as `name: none`.
    let removals: Vec<&String> = if w.full() {
        Vec::new()
    } else {
        b.legend_variants
            .keys()
            .filter(|k| !plot.legend_variants.contains_key(*k))
            .collect()
    };
    if (w.full() || plot.legend_variants != b.legend_variants)
        && !(plot.legend_variants.is_empty() && removals.is_empty())
    {
        let opened = w.open_map("legend_variants");
        let mut names: Vec<&String> = plot
            .legend_variants
            .keys()
            .chain(removals.iter().copied())
            .collect();
        names.sort();
        for name in names {
            let Some(variant) = plot.legend_variants.get(name) else {
                w.scalar(&yaml_str(name), "none");
                continue;
            };
            let base_variant = b.legend_variants.get(name);
            if !w.full() && base_variant == Some(variant) {
                continue;
            }
            let empty;
            let base_or_empty = match base_variant {
                Some(v) if !w.full() => v,
                _ => {
                    empty = LegendTheme::default();
                    &empty
                }
            };
            let opened = w.open_map(&yaml_str(name));
            let full = w.full() || base_variant.is_none();
            w.with_full(full, |w| emit_legend_fields(w, variant, base_or_empty));
            w.close_map(&yaml_str(name), opened, Empty::Emit);
        }
        w.close_map("legend_variants", opened, Empty::Omit);
    }
}

/// The `plot.strip` group: the sided strip background and text, and
/// the strip padding.
pub(super) fn emit_strip(w: &mut Emitter, plot: &PlotTheme, b: &PlotTheme) {
    let strip_differs = w.full()
        || plot.strip_background != b.strip_background
        || plot.strip_text != b.strip_text
        || plot.strip_padding != b.strip_padding;
    if strip_differs {
        let opened = w.open_map("strip");
        emit_sided(
            w,
            "background",
            &plot.strip_background,
            &b.strip_background,
            emit_rect_element,
        );
        emit_sided(
            w,
            "text",
            &plot.strip_text,
            &b.strip_text,
            emit_text_element,
        );
        w.margin("padding", plot.strip_padding, b.strip_padding);
        w.close_map("strip", opened, Empty::Omit);
    }
}
