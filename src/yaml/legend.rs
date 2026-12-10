//! The legend and strip subtrees: `plot.legend` (the theme's own
//! legend, plus the plot-level `spacing` / `gap`), the named
//! `plot.legend_variants`, and `plot.strip` (the sided strip
//! background / text and their padding) — plus the `blank` expanders
//! for each.

use serde_yaml::Value;

use super::axis::{blank_axis_slots_conditional, blank_sided, parse_axis_value, parse_sided};
use super::element;
use super::error::{Result, ThemeYamlError};
use super::scalar;
use super::value::Map;
use super::words;
use crate::theme::plot::PlotThemePart;
use crate::theme::{Element, LegendThemePart, Palette};

/// Blank every element slot a legend part carries, except slots the
/// document states — a `Blank` here would veto the exemption at
/// resolve time.
pub(crate) fn blank_legend(legend: &mut LegendThemePart) {
    if legend.background.is_none() {
        legend.background = Some(Element::Blank);
    }
    if legend.title.is_none() {
        legend.title = Some(Element::Blank);
    }
    let axis = legend.axis.get_or_insert_with(Default::default);
    blank_axis_slots_conditional(axis);
    let key = legend.key.get_or_insert_with(Default::default);
    if key.frame.is_none() {
        key.frame = Some(Element::Blank);
    }
    let bar = legend.bar.get_or_insert_with(Default::default);
    if bar.frame.is_none() {
        bar.frame = Some(Element::Blank);
    }
}

/// Blank the strip background and text containers' unstated slots.
pub(crate) fn blank_strip(plot: &mut PlotThemePart) {
    blank_sided(plot.strip_background.get_or_insert_with(Default::default));
    blank_sided(plot.strip_text.get_or_insert_with(Default::default));
}

/// The `plot.legend` map on the theme's own legend — `spacing` and
/// `gap` land on the plot part, everything else on the legend part.
pub(crate) fn parse_legend(
    plot: &mut PlotThemePart,
    value: &Value,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_legend(plot.legend.get_or_insert_with(Default::default));
        return Ok(());
    }
    let mut map = Map::track(path, value)?;
    if map.take_bool("blank")? == Some(true) {
        blank_legend(plot.legend.get_or_insert_with(Default::default));
    }
    if let Some(v) = map.take("spacing")? {
        plot.legend_spacing = Some(scalar::parse_length(v, &format!("{path}.spacing"))?);
    }
    if let Some(v) = map.take("gap")? {
        plot.legend_gap = Some(scalar::parse_length(v, &format!("{path}.gap"))?);
    }
    parse_legend_fields(
        plot.legend.get_or_insert_with(Default::default),
        &mut map,
        palette,
        path,
    )?;
    map.finish()?;
    Ok(())
}

/// The `LegendTheme` field keys of a legend map.
fn parse_legend_fields(
    legend: &mut LegendThemePart,
    map: &mut Map,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if let Some(v) = map.take("background")? {
        legend.background = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.background"),
            element::parse_rect_element,
        )?);
    }
    if let Some(v) = map.take("title")? {
        legend.title = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.title"),
            element::parse_text_element,
        )?);
    }
    // `text` is sugar for the key labels — the shared axis theme's
    // `text` slot.
    if let Some(v) = map.take("text")? {
        legend.axis.get_or_insert_with(Default::default).text = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.text"),
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("margin")? {
        let parsed = scalar::parse_margin_part(v, &format!("{path}.margin"))?;
        legend.margin = Some(match legend.margin {
            Some(ref existing) => parsed.cascade(existing),
            None => parsed,
        });
    }
    if let Some(v) = map.take("padding")? {
        let parsed = scalar::parse_margin_part(v, &format!("{path}.padding"))?;
        legend.padding = Some(match legend.padding {
            Some(ref existing) => parsed.cascade(existing),
            None => parsed,
        });
    }
    if let Some(v) = map.take("direction")? {
        legend.direction = Some(scalar::word_in(
            v,
            &format!("{path}.direction"),
            words::DIRECTION_WORDS,
            |other| format!("unknown direction `{other}` (expected auto, horizontal or vertical)"),
        )?);
    }
    if let Some(v) = map.take("axis")? {
        parse_axis_value(
            legend.axis.get_or_insert_with(Default::default),
            v,
            palette,
            &format!("{path}.axis"),
        )?;
    }
    if let Some(v) = map.take("key")? {
        let kpath = format!("{path}.key");
        if matches!(v, Value::String(s) if s == "blank") {
            legend.key.get_or_insert_with(Default::default).frame = Some(Element::Blank);
        } else {
            let mut key = Map::track(&kpath, v)?;
            let key_part = legend.key.get_or_insert_with(Default::default);
            if let Some(f) = key.take("frame")? {
                key_part.frame = Some(element::parse_slot(
                    f,
                    palette,
                    &format!("{kpath}.frame"),
                    element::parse_rect_element,
                )?);
            }
            if let Some(w) = key.take_opt("width", scalar::parse_length)? {
                key_part.width = Some(w);
            }
            if let Some(h) = key.take_opt("height", scalar::parse_length)? {
                key_part.height = Some(h);
            }
            if let Some(s) = key.take("spacing")? {
                key_part.spacing = Some(scalar::parse_length(s, &format!("{kpath}.spacing"))?);
            }
            key.finish()?;
        }
    }
    if let Some(v) = map.take("bar")? {
        let bpath = format!("{path}.bar");
        if matches!(v, Value::String(s) if s == "blank") {
            legend.bar.get_or_insert_with(Default::default).frame = Some(Element::Blank);
        } else {
            let mut bar = Map::track(&bpath, v)?;
            let bar_part = legend.bar.get_or_insert_with(Default::default);
            if let Some(l) = bar.take_opt("length", scalar::parse_length)? {
                bar_part.length = Some(l);
            }
            if let Some(w) = bar.take_opt("width", scalar::parse_length)? {
                bar_part.width = Some(w);
            }
            if let Some(f) = bar.take("frame")? {
                bar_part.frame = Some(element::parse_slot(
                    f,
                    palette,
                    &format!("{bpath}.frame"),
                    element::parse_rect_element,
                )?);
            }
            bar.finish()?;
        }
    }
    Ok(())
}

/// The `plot.legend_variants` map: named legends that state only their
/// differences — where the part lands each merges over the variant of
/// the same name, or over the base legend. `none` removes a variant.
pub(crate) fn parse_legend_variants(
    plot: &mut PlotThemePart,
    value: &Value,
    palette: &Palette,
) -> Result<()> {
    let Value::Mapping(entries) = value else {
        return Err(ThemeYamlError::at("plot.legend_variants", "expected a map"));
    };
    for (k, variant) in entries {
        let name = k
            .as_str()
            .ok_or_else(|| ThemeYamlError::at("plot.legend_variants", "non-string key"))?;
        let path = format!("plot.legend_variants.{name}");
        // `none` removes the variant where the part lands.
        if matches!(variant, Value::String(s) if s == "none") {
            plot.legend_variants.insert(name.to_string(), None);
            continue;
        }
        let mut legend = LegendThemePart::default();
        if matches!(variant, Value::String(s) if s == "blank") {
            blank_legend(&mut legend);
        } else {
            let mut vmap = Map::track(&path, variant)?;
            if vmap.take_bool("blank")? == Some(true) {
                blank_legend(&mut legend);
            }
            parse_legend_fields(&mut legend, &mut vmap, palette, &path)?;
            vmap.finish()?;
        }
        plot.legend_variants.insert(name.to_string(), Some(legend));
    }
    Ok(())
}

/// The `plot.strip` group: background, text and padding.
pub(crate) fn parse_strip(
    plot: &mut PlotThemePart,
    value: &Value,
    palette: &Palette,
) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_strip(plot);
        return Ok(());
    }
    let mut map = Map::track("plot.strip", value)?;
    // Blank expansion runs after the sibling keys parse, so a slot
    // they state is left alone as an exemption (see `blank_sided`).
    let blank_all = map.take_bool("blank")? == Some(true);
    if let Some(v) = map.take("background")? {
        parse_sided(
            plot.strip_background.get_or_insert_with(Default::default),
            v,
            palette,
            "plot.strip.background",
            element::parse_rect_element,
        )?;
    }
    if let Some(v) = map.take("text")? {
        parse_sided(
            plot.strip_text.get_or_insert_with(Default::default),
            v,
            palette,
            "plot.strip.text",
            element::parse_text_element,
        )?;
    }
    if let Some(v) = map.take("padding")? {
        let parsed = scalar::parse_margin_part(v, "plot.strip.padding")?;
        plot.strip_padding = Some(match plot.strip_padding {
            Some(ref existing) => parsed.cascade(existing),
            None => parsed,
        });
    }
    map.finish()?;
    if blank_all {
        blank_strip(plot);
    }
    Ok(())
}
