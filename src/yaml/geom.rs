//! The `plot.geom` map: default styles for the four mark archetypes
//! — point, line, polygon, text. Every field is a tri-state: absent
//! leaves the base, `null` (or `none`, on a color) clears it, a value
//! sets it.

use super::error::Result;
use super::scalar;
use super::value::{self, Map, Taken};
use crate::theme::{GeomThemePart, Palette, TextFontClear, ThemeColor};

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

/// The `plot.geom` map: per-archetype default styles.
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
        if let Some(s) = m.take_opt("marker_outline", scalar::parse_pt)? {
            point.marker_outline_pt = Some(s);
        }
        m.finish()?;
    }
    if let Some(v) = map.take("line")? {
        let path = "plot.geom.line";
        let mut m = Map::track(path, v)?;
        let line = geom.line.get_or_insert_with(Default::default);
        if let Some(c) = take_geom_color(&mut m, "stroke", palette)? {
            line.stroke = Some(c);
        }
        if let Some(w) = m.take_opt("width", scalar::parse_pt)? {
            line.linewidth_pt = Some(w);
        }
        if let Some(v) = m.take("cap")? {
            line.cap = Some(scalar::parse_cap(v, "plot.geom.line.cap")?);
        }
        if let Some(v) = m.take("join")? {
            line.join = Some(scalar::parse_join(v, "plot.geom.line.join")?);
        }
        m.finish()?;
    }
    if let Some(v) = map.take("polygon")? {
        let path = "plot.geom.polygon";
        let mut m = Map::track(path, v)?;
        let polygon = geom.polygon.get_or_insert_with(Default::default);
        if let Some(c) = take_geom_color(&mut m, "fill", palette)? {
            polygon.fill = Some(c);
        }
        if let Some(c) = take_geom_color(&mut m, "stroke", palette)? {
            polygon.stroke = Some(c);
        }
        if let Some(w) = m.take_opt("width", scalar::parse_pt)? {
            polygon.linewidth_pt = Some(w);
        }
        if let Some(v) = m.take("cap")? {
            polygon.cap = Some(scalar::parse_cap(v, "plot.geom.polygon.cap")?);
        }
        if let Some(v) = m.take("join")? {
            polygon.join = Some(scalar::parse_join(v, "plot.geom.polygon.join")?);
        }
        m.finish()?;
    }
    if let Some(v) = map.take("text")? {
        let path = "plot.geom.text";
        let mut m = Map::track(path, v)?;
        let text = geom.text.get_or_insert_with(Default::default);
        if let Some(s) = m.take_opt("size", scalar::parse_pt)? {
            text.size_pt = Some(s);
        }
        match m.take_resettable("font")? {
            Taken::Absent => {}
            Taken::Reset => text.font_clear.push(TextFontClear::Font),
            Taken::Value(v) => {
                let font_path = "plot.geom.text.font";
                let mut font_map = Map::track(font_path, v)?;
                let (spec, resets) = scalar::parse_font_spec(&mut font_map, font_path)?;
                text.font = Some(spec);
                for r in resets {
                    text.font_clear.push(match r {
                        "family" => TextFontClear::Family,
                        "weight" => TextFontClear::Weight,
                        "width" => TextFontClear::Width,
                        _ => TextFontClear::Style,
                    });
                }
            }
        }
        if let Some(c) = take_geom_color(&mut m, "fill", palette)? {
            text.fill = Some(c);
        }
        if let Some(x) = m.take_opt("anchor_x", value::as_f64)? {
            text.anchor_x = Some(x);
        }
        if let Some(y) = m.take_opt("anchor_y", value::as_f64)? {
            text.anchor_y = Some(y);
        }
        if let Some(c) = take_geom_color(&mut m, "bg_fill", palette)? {
            text.bg_fill = Some(c);
        }
        if let Some(c) = take_geom_color(&mut m, "bg_stroke", palette)? {
            text.bg_stroke = Some(c);
        }
        if let Some(w) = m.take_opt("bg_linewidth", scalar::parse_pt)? {
            text.bg_linewidth_pt = Some(w);
        }
        if let Some(v) = m.take("tracking")? {
            text.tracking = Some(value::as_f64(v, "plot.geom.text.tracking")?);
        }
        if let Some(v) = m.take("underline")? {
            text.underline = Some(value::as_bool(v, "plot.geom.text.underline")?);
        }
        if let Some(v) = m.take("strikethrough")? {
            text.strikethrough = Some(value::as_bool(v, "plot.geom.text.strikethrough")?);
        }
        if let Some(c) = take_geom_color(&mut m, "text_stroke", palette)? {
            text.text_stroke = Some(c);
        }
        if let Some(w) = m.take_opt("text_linewidth", scalar::parse_pt)? {
            text.text_linewidth_pt = Some(w);
        }
        if let Some(v) = m.take("markdown")? {
            text.markdown = Some(value::as_bool(v, "plot.geom.text.markdown")?);
        }
        m.finish()?;
    }
    map.finish()?;
    Ok(())
}
