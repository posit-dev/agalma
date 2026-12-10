//! The `plot.geom` map: the four archetypes' concrete defaults —
//! point, line, polygon, text — per field in diff mode.

use super::scalar::{color_str, fmt_num, fmt_pt, opt, yaml_str};
use super::{Emitter, Empty};
use crate::theme::geom::{LineDefaults, ShapeDefaults, TextDefaults};
use crate::theme::{FontSpec, GeomTheme, ThemeColor};
use crate::yaml::words;

/// A tri-state geom color: `none` for the terminal no-color, the
/// color expression otherwise.
fn geom_color(color: &Option<ThemeColor>) -> String {
    match color {
        Some(c) => color_str(c),
        None => "none".to_string(),
    }
}

/// The `plot.geom` map: every archetype's concrete defaults, per
/// field in diff mode.
pub(super) fn emit_geom(w: &mut Emitter, geom: &GeomTheme, base: &GeomTheme) {
    let opened = w.open_map("geom");
    {
        let d = &geom.point;
        if w.differs(d, &base.point) {
            let opened = w.open_map("point");
            if w.differs(&d.size_pt, &base.point.size_pt) {
                w.scalar("size", &opt(&d.size_pt, fmt_pt));
            }
            if w.differs(&d.shape, &base.point.shape) {
                w.scalar(
                    "shape",
                    &d.shape
                        .as_deref()
                        .map(yaml_str)
                        .unwrap_or_else(|| "null".to_string()),
                );
            }
            if w.differs(&d.fill, &base.point.fill) {
                w.scalar("fill", &geom_color(&d.fill));
            }
            if w.differs(&d.stroke, &base.point.stroke) {
                w.scalar("stroke", &geom_color(&d.stroke));
            }
            if w.differs(&d.stroke_width_pt, &base.point.stroke_width_pt) {
                w.scalar("stroke_width", &opt(&d.stroke_width_pt, fmt_pt));
            }
            if w.differs(&d.marker_outline_pt, &base.point.marker_outline_pt) {
                w.scalar("marker_outline", &opt(&d.marker_outline_pt, fmt_pt));
            }
            w.close_map("point", opened, Empty::Emit);
        }
    }
    if w.differs(&geom.line, &base.line) {
        let opened = w.open_map("line");
        emit_line_defaults(w, &geom.line, &base.line);
        w.close_map("line", opened, Empty::Emit);
    }
    if w.differs(&geom.polygon, &base.polygon) {
        let opened = w.open_map("polygon");
        emit_shape_defaults(w, &geom.polygon, &base.polygon);
        w.close_map("polygon", opened, Empty::Emit);
    }
    if w.differs(&geom.text, &base.text) {
        let opened = w.open_map("text");
        emit_text_defaults(w, &geom.text, &base.text);
        w.close_map("text", opened, Empty::Emit);
    }
    w.close_map("geom", opened, Empty::Omit);
}

/// Stroke-only geom defaults (`line`).
fn emit_line_defaults(w: &mut Emitter, d: &LineDefaults, b: &LineDefaults) {
    if w.differs(&d.stroke, &b.stroke) {
        w.scalar("stroke", &geom_color(&d.stroke));
    }
    if w.differs(&d.linewidth_pt, &b.linewidth_pt) {
        w.scalar("width", &opt(&d.linewidth_pt, fmt_pt));
    }
    if w.differs(&d.cap, &b.cap) {
        w.scalar("cap", words::word(words::CAP_WORDS, &d.cap));
    }
    if w.differs(&d.join, &b.join) {
        w.scalar("join", words::word(words::JOIN_WORDS, &d.join));
    }
}

/// Fill + stroke geom defaults (`polygon`).
fn emit_shape_defaults(w: &mut Emitter, d: &ShapeDefaults, b: &ShapeDefaults) {
    if w.differs(&d.fill, &b.fill) {
        w.scalar("fill", &geom_color(&d.fill));
    }
    if w.differs(&d.stroke, &b.stroke) {
        w.scalar("stroke", &geom_color(&d.stroke));
    }
    if w.differs(&d.linewidth_pt, &b.linewidth_pt) {
        w.scalar("width", &opt(&d.linewidth_pt, fmt_pt));
    }
    if w.differs(&d.cap, &b.cap) {
        w.scalar("cap", words::word(words::CAP_WORDS, &d.cap));
    }
    if w.differs(&d.join, &b.join) {
        w.scalar("join", words::word(words::JOIN_WORDS, &d.join));
    }
}

/// Text geom defaults (`text`).
fn emit_text_defaults(w: &mut Emitter, d: &TextDefaults, b: &TextDefaults) {
    if w.differs(&d.size_pt, &b.size_pt) {
        w.scalar("size", &opt(&d.size_pt, fmt_pt));
    }
    // An empty font spec emits nothing — `font: {}` is noise —
    // unless the base's holds fields the empty spec resets.
    let font_needed = if w.full() {
        d.font != FontSpec::default() || b.font != FontSpec::default()
    } else {
        d.font != b.font
    };
    if font_needed {
        let opened = w.open_map("font");
        super::element::emit_font_spec(w, &d.font, &b.font);
        w.close_map("font", opened, Empty::Omit);
    }
    if w.differs(&d.fill, &b.fill) {
        w.scalar("fill", &geom_color(&d.fill));
    }
    if w.differs(&d.anchor_x, &b.anchor_x) {
        w.scalar("anchor_x", &opt(&d.anchor_x, |v| fmt_num(*v)));
    }
    if w.differs(&d.anchor_y, &b.anchor_y) {
        w.scalar("anchor_y", &opt(&d.anchor_y, |v| fmt_num(*v)));
    }
    if w.differs(&d.bg_fill, &b.bg_fill) {
        w.scalar("bg_fill", &geom_color(&d.bg_fill));
    }
    if w.differs(&d.bg_stroke, &b.bg_stroke) {
        w.scalar("bg_stroke", &geom_color(&d.bg_stroke));
    }
    if w.differs(&d.bg_linewidth_pt, &b.bg_linewidth_pt) {
        w.scalar("bg_linewidth", &opt(&d.bg_linewidth_pt, fmt_pt));
    }
    if w.differs(&d.tracking, &b.tracking) {
        w.scalar("tracking", &fmt_num(d.tracking));
    }
    if w.differs(&d.underline, &b.underline) {
        w.scalar("underline", &d.underline.to_string());
    }
    if w.differs(&d.strikethrough, &b.strikethrough) {
        w.scalar("strikethrough", &d.strikethrough.to_string());
    }
    if w.differs(&d.text_stroke, &b.text_stroke) {
        w.scalar("text_stroke", &geom_color(&d.text_stroke));
    }
    if w.differs(&d.text_linewidth_pt, &b.text_linewidth_pt) {
        w.scalar("text_linewidth", &opt(&d.text_linewidth_pt, fmt_pt));
    }
    if w.differs(&d.markdown, &b.markdown) {
        w.scalar("markdown", &d.markdown.to_string());
    }
}
