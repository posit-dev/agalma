//! The `plot.geom` map: per-geom default styles — point, the
//! stroke-only and fill + stroke families, the three text geoms (which
//! share one field parser through [`TextGeomFields`]), image, and the
//! shared marker outline. Every field is a tri-state: absent leaves
//! the base, `null` (or `none`, on a color) clears it, a value sets it.

use super::error::{Result, ThemeYamlError};
use super::scalar;
use super::value::{self, Map};
use crate::theme::{GeomThemePart, Palette, ThemeColor};

/// A tri-state `Option<ThemeColor>` field on a geom default: key
/// absent leaves the base, `none` or `null` sets `None`, a color sets
/// `Some`.
fn take_geom_color(
    map: &mut Map,
    key: &str,
    palette: &Palette,
) -> Result<Option<Option<ThemeColor>>> {
    Ok(map
        .take_opt(key, |v, p| scalar::parse_color_or_none(v, palette, p))?
        .map(Option::flatten))
}

/// Stroke-only geom defaults (`line`, `segment`, `bspline`).
fn parse_line_defaults(
    defaults: &mut crate::theme::LineDefaultsPart,
    map: &mut Map,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if let Some(c) = take_geom_color(map, "stroke", palette)? {
        defaults.stroke = Some(c);
    }
    if let Some(w) = map.take_opt("width", scalar::parse_pt)? {
        defaults.linewidth_pt = Some(w);
    }
    if let Some(v) = map.take("cap")? {
        defaults.cap = Some(scalar::parse_cap(v, &format!("{path}.cap"))?);
    }
    if let Some(v) = map.take("join")? {
        defaults.join = Some(scalar::parse_join(v, &format!("{path}.join"))?);
    }
    map.finish()?;
    Ok(())
}

/// Fill + stroke geom defaults (`polygon`, `rect`, `ellipse`,
/// `wedge`, `ribbon`, `ribbon_bspline`).
fn parse_shape_defaults(
    defaults: &mut crate::theme::ShapeDefaultsPart,
    map: &mut Map,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if let Some(c) = take_geom_color(map, "fill", palette)? {
        defaults.fill = Some(c);
    }
    if let Some(c) = take_geom_color(map, "stroke", palette)? {
        defaults.stroke = Some(c);
    }
    if let Some(w) = map.take_opt("width", scalar::parse_pt)? {
        defaults.linewidth_pt = Some(w);
    }
    if let Some(v) = map.take("cap")? {
        defaults.cap = Some(scalar::parse_cap(v, &format!("{path}.cap"))?);
    }
    if let Some(v) = map.take("join")? {
        defaults.join = Some(scalar::parse_join(v, &format!("{path}.join"))?);
    }
    map.finish()?;
    Ok(())
}

/// The fields `TextDefaultsPart` and `TextFitDefaultsPart` share.
fn parse_text_geom_fields(
    map: &mut Map,
    palette: &Palette,
    path: &str,
    fields: &mut TextGeomFields,
) -> Result<()> {
    if let Some(w) = map.take_opt("weight", scalar::parse_weight)? {
        *fields.weight = Some(w);
    }
    if let Some(c) = take_geom_color(map, "fill", palette)? {
        *fields.fill = Some(c);
    }
    if let Some(bg_fill) = fields.bg_fill.as_deref_mut() {
        if let Some(c) = take_geom_color(map, "bg_fill", palette)? {
            *bg_fill = Some(c);
        }
    }
    if let Some(bg_stroke) = fields.bg_stroke.as_deref_mut() {
        if let Some(c) = take_geom_color(map, "bg_stroke", palette)? {
            *bg_stroke = Some(c);
        }
    }
    if let Some(bg_linewidth_pt) = fields.bg_linewidth_pt.as_deref_mut() {
        if let Some(w) = map.take_opt("bg_linewidth", scalar::parse_pt)? {
            *bg_linewidth_pt = Some(w);
        }
    }
    if let Some(v) = map.take("tracking")? {
        *fields.tracking = Some(value::as_f64(v, &format!("{path}.tracking"))?);
    }
    if let Some(v) = map.take("underline")? {
        *fields.underline = Some(value::as_bool(v, &format!("{path}.underline"))?);
    }
    if let Some(v) = map.take("strikethrough")? {
        *fields.strikethrough = Some(value::as_bool(v, &format!("{path}.strikethrough"))?);
    }
    if let Some(c) = take_geom_color(map, "text_stroke", palette)? {
        *fields.text_stroke = Some(c);
    }
    if let Some(w) = map.take_opt("text_linewidth", scalar::parse_pt)? {
        *fields.text_linewidth_pt = Some(w);
    }
    if let Some(v) = map.take("markdown")? {
        *fields.markdown = Some(value::as_bool(v, &format!("{path}.markdown"))?);
    }
    Ok(())
}

/// Mutable views onto the fields `TextDefaultsPart` /
/// `TextPathDefaultsPart` / `TextFitDefaultsPart` share, so one
/// parser covers all three. The `bg_*` fields are views only where
/// the part carries them — `None` for `TextPathDefaultsPart`, and
/// the parser never takes those keys, so they surface as unknown.
struct TextGeomFields<'a> {
    weight: &'a mut Option<Option<u16>>,
    fill: &'a mut Option<Option<ThemeColor>>,
    bg_fill: Option<&'a mut Option<Option<ThemeColor>>>,
    bg_stroke: Option<&'a mut Option<Option<ThemeColor>>>,
    bg_linewidth_pt: Option<&'a mut Option<Option<f64>>>,
    tracking: &'a mut Option<f64>,
    underline: &'a mut Option<bool>,
    strikethrough: &'a mut Option<bool>,
    text_stroke: &'a mut Option<Option<ThemeColor>>,
    text_linewidth_pt: &'a mut Option<Option<f64>>,
    markdown: &'a mut Option<bool>,
}

/// The `plot.geom` map: per-geom default styles.
pub(crate) fn parse_geom(geom: &mut GeomThemePart, map: &mut Map, palette: &Palette) -> Result<()> {
    if let Some(v) = map.take("point")? {
        let path = "plot.geom.point";
        let mut m = Map::track(path, v)?;
        let point = geom.point.get_or_insert_with(Default::default);
        if let Some(s) = m.take_opt("size", scalar::parse_pt)? {
            point.size_pt = Some(s);
        }
        match m.take_resettable("shape")? {
            value::Taken::Absent => {}
            value::Taken::Reset => point.shape = Some(None),
            value::Taken::Value(s) => {
                point.shape = Some(Some(std::sync::Arc::from(value::as_str(
                    s,
                    "plot.geom.point.shape",
                )?)));
            }
        }
        if let Some(c) = take_geom_color(&mut m, "fill", palette)? {
            point.fill = Some(c);
        }
        if let Some(c) = take_geom_color(&mut m, "stroke", palette)? {
            point.stroke = Some(c);
        }
        if let Some(s) = m.take_opt("stroke_width", scalar::parse_pt)? {
            point.stroke_width_pt = Some(s);
        }
        m.finish()?;
    }
    for key in ["line", "segment", "bspline", "s9", "catmull_rom"] {
        if let Some(v) = map.take(key)? {
            let path = format!("plot.geom.{key}");
            let mut m = Map::track(&path, v)?;
            let defaults = match key {
                "line" => geom.line.get_or_insert_with(Default::default),
                "segment" => geom.segment.get_or_insert_with(Default::default),
                "bspline" => geom.bspline.get_or_insert_with(Default::default),
                "s9" => geom.s9.get_or_insert_with(Default::default),
                _ => geom.catmull_rom.get_or_insert_with(Default::default),
            };
            parse_line_defaults(defaults, &mut m, palette, &path)?;
        }
    }
    for key in [
        "polygon",
        "polygon_bspline",
        "polygon_s9",
        "polygon_catmull_rom",
        "rect",
        "ellipse",
        "wedge",
        "ribbon",
        "ribbon_bspline",
        "ribbon_s9",
        "ribbon_catmull_rom",
    ] {
        if let Some(v) = map.take(key)? {
            let path = format!("plot.geom.{key}");
            let mut m = Map::track(&path, v)?;
            let defaults = match key {
                "polygon" => geom.polygon.get_or_insert_with(Default::default),
                "polygon_bspline" => geom.polygon_bspline.get_or_insert_with(Default::default),
                "polygon_s9" => geom.polygon_s9.get_or_insert_with(Default::default),
                "polygon_catmull_rom" => geom
                    .polygon_catmull_rom
                    .get_or_insert_with(Default::default),
                "rect" => geom.rect.get_or_insert_with(Default::default),
                "ellipse" => geom.ellipse.get_or_insert_with(Default::default),
                "wedge" => geom.wedge.get_or_insert_with(Default::default),
                "ribbon" => geom.ribbon.get_or_insert_with(Default::default),
                "ribbon_bspline" => geom.ribbon_bspline.get_or_insert_with(Default::default),
                "ribbon_s9" => geom.ribbon_s9.get_or_insert_with(Default::default),
                _ => geom.ribbon_catmull_rom.get_or_insert_with(Default::default),
            };
            parse_shape_defaults(defaults, &mut m, palette, &path)?;
        }
    }
    if let Some(v) = map.take("text")? {
        let path = "plot.geom.text";
        let mut m = Map::track(path, v)?;
        let defaults = geom.text.get_or_insert_with(Default::default);
        if let Some(s) = m.take_opt("size", scalar::parse_pt)? {
            defaults.size_pt = Some(s);
        }
        if let Some(x) = m.take_opt("anchor_x", value::as_f64)? {
            defaults.anchor_x = Some(x);
        }
        if let Some(y) = m.take_opt("anchor_y", value::as_f64)? {
            defaults.anchor_y = Some(y);
        }
        let mut fields = TextGeomFields {
            weight: &mut defaults.weight,
            fill: &mut defaults.fill,
            bg_fill: Some(&mut defaults.bg_fill),
            bg_stroke: Some(&mut defaults.bg_stroke),
            bg_linewidth_pt: Some(&mut defaults.bg_linewidth_pt),
            tracking: &mut defaults.tracking,
            underline: &mut defaults.underline,
            strikethrough: &mut defaults.strikethrough,
            text_stroke: &mut defaults.text_stroke,
            text_linewidth_pt: &mut defaults.text_linewidth_pt,
            markdown: &mut defaults.markdown,
        };
        parse_text_geom_fields(&mut m, palette, path, &mut fields)?;
        m.finish()?;
    }
    if let Some(v) = map.take("text_path")? {
        let path = "plot.geom.text_path";
        let mut m = Map::track(path, v)?;
        let defaults = geom.text_path.get_or_insert_with(Default::default);
        if let Some(s) = m.take_opt("size", scalar::parse_pt)? {
            defaults.size_pt = Some(s);
        }
        if let Some(x) = m.take_opt("anchor_x", value::as_f64)? {
            defaults.anchor_x = Some(x);
        }
        if let Some(y) = m.take_opt("anchor_y", value::as_f64)? {
            defaults.anchor_y = Some(y);
        }
        let mut fields = TextGeomFields {
            weight: &mut defaults.weight,
            fill: &mut defaults.fill,
            bg_fill: None,
            bg_stroke: None,
            bg_linewidth_pt: None,
            tracking: &mut defaults.tracking,
            underline: &mut defaults.underline,
            strikethrough: &mut defaults.strikethrough,
            text_stroke: &mut defaults.text_stroke,
            text_linewidth_pt: &mut defaults.text_linewidth_pt,
            markdown: &mut defaults.markdown,
        };
        parse_text_geom_fields(&mut m, palette, path, &mut fields)?;
        m.finish()?;
    }
    if let Some(v) = map.take("text_fit")? {
        let path = "plot.geom.text_fit";
        let mut m = Map::track(path, v)?;
        let defaults = geom.text_fit.get_or_insert_with(Default::default);
        if let Some(s) = m.take_opt("min_font", scalar::parse_pt)? {
            defaults.min_font_pt = Some(s);
        }
        if let Some(s) = m.take_opt("max_font", scalar::parse_pt)? {
            defaults.max_font_pt = Some(s);
        }
        let mut fields = TextGeomFields {
            weight: &mut defaults.weight,
            fill: &mut defaults.fill,
            bg_fill: Some(&mut defaults.bg_fill),
            bg_stroke: Some(&mut defaults.bg_stroke),
            bg_linewidth_pt: Some(&mut defaults.bg_linewidth_pt),
            tracking: &mut defaults.tracking,
            underline: &mut defaults.underline,
            strikethrough: &mut defaults.strikethrough,
            text_stroke: &mut defaults.text_stroke,
            text_linewidth_pt: &mut defaults.text_linewidth_pt,
            markdown: &mut defaults.markdown,
        };
        parse_text_geom_fields(&mut m, palette, path, &mut fields)?;
        m.finish()?;
    }
    if let Some(v) = map.take("image")? {
        let path = "plot.geom.image";
        let mut m = Map::track(path, v)?;
        let defaults = geom.image.get_or_insert_with(Default::default);
        if let Some(x) = m.take_opt("anchor_x", value::as_f64)? {
            defaults.anchor_x = Some(x);
        }
        if let Some(y) = m.take_opt("anchor_y", value::as_f64)? {
            defaults.anchor_y = Some(y);
        }
        if let Some(v) = m.take("fit")? {
            defaults.fit = Some(scalar::parse_fit(v, "plot.geom.image.fit")?);
        }
        if let Some(v) = m.take("sampling")? {
            defaults.sampling = Some(scalar::parse_sampling(v, "plot.geom.image.sampling")?);
        }
        if let Some(o) = m.take_opt("opacity", value::as_f64)? {
            if let Some(v) = o {
                if !(0.0..=1.0).contains(&v) {
                    return Err(ThemeYamlError::at(
                        format!("{path}.opacity"),
                        "opacity must be in 0..=1",
                    ));
                }
            }
            defaults.opacity = Some(o);
        }
        m.finish()?;
    }
    if let Some(o) = map.take_opt("marker_outline", scalar::parse_pt)? {
        geom.marker_outline_pt = Some(o);
    }
    map.finish()?;
    Ok(())
}
