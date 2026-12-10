//! The `plot.geom` map: every geom's concrete defaults — point, the
//! stroke-only and fill + stroke families, the three text geoms
//! (sharing one field emitter through [`TextGeomFieldsRef`]), image,
//! and the shared marker outline — per field in diff mode.

use super::scalar::{color_str, fmt_num, fmt_pt, opt, weight_str, yaml_str};
use super::{Emitter, Empty};
use crate::theme::geom::{
    ImageDefaults, LineDefaults, ShapeDefaults, TextDefaults, TextFitDefaults,
};
use crate::theme::{GeomTheme, ThemeColor};
use crate::yaml::words;

/// A tri-state geom color: `none` for the terminal no-color, the
/// color expression otherwise.
fn geom_color(color: &Option<ThemeColor>) -> String {
    match color {
        Some(c) => color_str(c),
        None => "none".to_string(),
    }
}

/// The `plot.geom` map: every geom's concrete defaults, per field in
/// diff mode.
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
            w.close_map("point", opened, Empty::Emit);
        }
    }
    for (key, d, b) in [
        ("line", &geom.line, &base.line),
        ("segment", &geom.segment, &base.segment),
        ("bspline", &geom.bspline, &base.bspline),
        ("s9", &geom.s9, &base.s9),
        ("catmull_rom", &geom.catmull_rom, &base.catmull_rom),
    ] {
        if w.differs(&d, &b) {
            let opened = w.open_map(key);
            emit_line_defaults(w, d, b);
            w.close_map(key, opened, Empty::Emit);
        }
    }
    for (key, d, b) in [
        ("polygon", &geom.polygon, &base.polygon),
        (
            "polygon_bspline",
            &geom.polygon_bspline,
            &base.polygon_bspline,
        ),
        ("polygon_s9", &geom.polygon_s9, &base.polygon_s9),
        (
            "polygon_catmull_rom",
            &geom.polygon_catmull_rom,
            &base.polygon_catmull_rom,
        ),
        ("rect", &geom.rect, &base.rect),
        ("ellipse", &geom.ellipse, &base.ellipse),
        ("wedge", &geom.wedge, &base.wedge),
        ("ribbon", &geom.ribbon, &base.ribbon),
        ("ribbon_bspline", &geom.ribbon_bspline, &base.ribbon_bspline),
        ("ribbon_s9", &geom.ribbon_s9, &base.ribbon_s9),
        (
            "ribbon_catmull_rom",
            &geom.ribbon_catmull_rom,
            &base.ribbon_catmull_rom,
        ),
    ] {
        if w.differs(&d, &b) {
            let opened = w.open_map(key);
            emit_shape_defaults(w, d, b);
            w.close_map(key, opened, Empty::Emit);
        }
    }
    {
        let (d, b) = (&geom.text, &base.text);
        if w.differs(&d, &b) {
            let opened = w.open_map("text");
            if w.differs(&d.size_pt, &b.size_pt) {
                w.scalar("size", &opt(&d.size_pt, fmt_pt));
            }
            if w.differs(&d.anchor_x, &b.anchor_x) {
                w.scalar("anchor_x", &opt(&d.anchor_x, |v| fmt_num(*v)));
            }
            if w.differs(&d.anchor_y, &b.anchor_y) {
                w.scalar("anchor_y", &opt(&d.anchor_y, |v| fmt_num(*v)));
            }
            emit_text_geom_fields(
                w,
                &TextGeomFieldsRef::from_text(d),
                &TextGeomFieldsRef::from_text(b),
            );
            w.close_map("text", opened, Empty::Emit);
        }
    }
    {
        let (d, b) = (&geom.text_path, &base.text_path);
        if w.differs(&d, &b) {
            let opened = w.open_map("text_path");
            if w.differs(&d.size_pt, &b.size_pt) {
                w.scalar("size", &opt(&d.size_pt, fmt_pt));
            }
            if w.differs(&d.anchor_x, &b.anchor_x) {
                w.scalar("anchor_x", &opt(&d.anchor_x, |v| fmt_num(*v)));
            }
            if w.differs(&d.anchor_y, &b.anchor_y) {
                w.scalar("anchor_y", &opt(&d.anchor_y, |v| fmt_num(*v)));
            }
            emit_text_geom_fields(
                w,
                &TextGeomFieldsRef::from_path(d),
                &TextGeomFieldsRef::from_path(b),
            );
            w.close_map("text_path", opened, Empty::Emit);
        }
    }
    {
        let d = &geom.text_fit;
        if w.differs(d, &base.text_fit) {
            let opened = w.open_map("text_fit");
            if w.differs(&d.min_font_pt, &base.text_fit.min_font_pt) {
                w.scalar("min_font", &opt(&d.min_font_pt, fmt_pt));
            }
            if w.differs(&d.max_font_pt, &base.text_fit.max_font_pt) {
                w.scalar("max_font", &opt(&d.max_font_pt, fmt_pt));
            }
            emit_text_geom_fields(
                w,
                &TextGeomFieldsRef::from_fit(d),
                &TextGeomFieldsRef::from_fit(&base.text_fit),
            );
            w.close_map("text_fit", opened, Empty::Emit);
        }
    }
    {
        let d: &ImageDefaults = &geom.image;
        if w.differs(d, &base.image) {
            let opened = w.open_map("image");
            if w.differs(&d.anchor_x, &base.image.anchor_x) {
                w.scalar("anchor_x", &opt(&d.anchor_x, |v| fmt_num(*v)));
            }
            if w.differs(&d.anchor_y, &base.image.anchor_y) {
                w.scalar("anchor_y", &opt(&d.anchor_y, |v| fmt_num(*v)));
            }
            if w.differs(&d.fit, &base.image.fit) {
                w.scalar("fit", words::word(words::IMAGE_FIT_WORDS, &d.fit));
            }
            if w.differs(&d.sampling, &base.image.sampling) {
                w.scalar("sampling", words::word(words::SAMPLING_WORDS, &d.sampling));
            }
            if w.differs(&d.opacity, &base.image.opacity) {
                w.scalar("opacity", &opt(&d.opacity, |v| fmt_num(*v)));
            }
            w.close_map("image", opened, Empty::Emit);
        }
    }
    if w.differs(&geom.marker_outline_pt, &base.marker_outline_pt) {
        w.scalar("marker_outline", &opt(&geom.marker_outline_pt, fmt_pt));
    }
    w.close_map("geom", opened, Empty::Omit);
}

/// Stroke-only geom defaults (`line`, `segment`, `bspline`).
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

/// Fill + stroke geom defaults (`polygon`, `rect`, `ellipse`,
/// `wedge`, `ribbon`, `ribbon_bspline`).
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

/// Read-only views onto the fields `TextDefaults` /
/// `TextPathDefaults` / `TextFitDefaults` share, so one emitter
/// covers all three. The `bg_*` fields are views only where the type
/// carries them — `None` for `TextPathDefaults`, which has no label
/// background.
struct TextGeomFieldsRef<'a> {
    weight: &'a Option<u16>,
    fill: &'a Option<ThemeColor>,
    bg_fill: Option<&'a Option<ThemeColor>>,
    bg_stroke: Option<&'a Option<ThemeColor>>,
    bg_linewidth_pt: Option<&'a Option<f64>>,
    tracking: &'a f64,
    underline: &'a bool,
    strikethrough: &'a bool,
    text_stroke: &'a Option<ThemeColor>,
    text_linewidth_pt: &'a Option<f64>,
    markdown: &'a bool,
}

impl<'a> TextGeomFieldsRef<'a> {
    fn from_text(d: &'a TextDefaults) -> Self {
        Self {
            weight: &d.weight,
            fill: &d.fill,
            bg_fill: Some(&d.bg_fill),
            bg_stroke: Some(&d.bg_stroke),
            bg_linewidth_pt: Some(&d.bg_linewidth_pt),
            tracking: &d.tracking,
            underline: &d.underline,
            strikethrough: &d.strikethrough,
            text_stroke: &d.text_stroke,
            text_linewidth_pt: &d.text_linewidth_pt,
            markdown: &d.markdown,
        }
    }

    fn from_path(d: &'a crate::theme::TextPathDefaults) -> Self {
        Self {
            weight: &d.weight,
            fill: &d.fill,
            bg_fill: None,
            bg_stroke: None,
            bg_linewidth_pt: None,
            tracking: &d.tracking,
            underline: &d.underline,
            strikethrough: &d.strikethrough,
            text_stroke: &d.text_stroke,
            text_linewidth_pt: &d.text_linewidth_pt,
            markdown: &d.markdown,
        }
    }

    fn from_fit(d: &'a TextFitDefaults) -> Self {
        Self {
            weight: &d.weight,
            fill: &d.fill,
            bg_fill: Some(&d.bg_fill),
            bg_stroke: Some(&d.bg_stroke),
            bg_linewidth_pt: Some(&d.bg_linewidth_pt),
            tracking: &d.tracking,
            underline: &d.underline,
            strikethrough: &d.strikethrough,
            text_stroke: &d.text_stroke,
            text_linewidth_pt: &d.text_linewidth_pt,
            markdown: &d.markdown,
        }
    }
}

/// The fields `TextDefaults` and `TextFitDefaults` share.
fn emit_text_geom_fields(w: &mut Emitter, d: &TextGeomFieldsRef, b: &TextGeomFieldsRef) {
    if w.differs(&d.weight, &b.weight) {
        w.scalar("weight", &opt(d.weight, |w| weight_str(*w)));
    }
    if w.differs(&d.fill, &b.fill) {
        w.scalar("fill", &geom_color(d.fill));
    }
    if let (Some(d_bg), Some(b_bg)) = (d.bg_fill, b.bg_fill) {
        if w.differs(&d_bg, &b_bg) {
            w.scalar("bg_fill", &geom_color(d_bg));
        }
    }
    if let (Some(d_bg), Some(b_bg)) = (d.bg_stroke, b.bg_stroke) {
        if w.differs(&d_bg, &b_bg) {
            w.scalar("bg_stroke", &geom_color(d_bg));
        }
    }
    if let (Some(d_bg), Some(b_bg)) = (d.bg_linewidth_pt, b.bg_linewidth_pt) {
        if w.differs(&d_bg, &b_bg) {
            w.scalar("bg_linewidth", &opt(d_bg, fmt_pt));
        }
    }
    if w.differs(&d.tracking, &b.tracking) {
        w.scalar("tracking", &fmt_num(*d.tracking));
    }
    if w.differs(&d.underline, &b.underline) {
        w.scalar("underline", &d.underline.to_string());
    }
    if w.differs(&d.strikethrough, &b.strikethrough) {
        w.scalar("strikethrough", &d.strikethrough.to_string());
    }
    if w.differs(&d.text_stroke, &b.text_stroke) {
        w.scalar("text_stroke", &geom_color(d.text_stroke));
    }
    if w.differs(&d.text_linewidth_pt, &b.text_linewidth_pt) {
        w.scalar("text_linewidth", &opt(d.text_linewidth_pt, fmt_pt));
    }
    if w.differs(&d.markdown, &b.markdown) {
        w.scalar("markdown", &d.markdown.to_string());
    }
}
