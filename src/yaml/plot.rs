//! The `plot` section: the panel group (background, border and the
//! two grid levels) and the dispatch to the axis, legend, strip and
//! geom subtrees, plus the `blank` expanders for the whole plot
//! sub-theme and for the panel.

use serde_yaml::Value;

use super::axis::{blank_per_axis, blank_per_channel, parse_per_axis, parse_per_channel};
use super::element;
use super::error::Result;
use super::geom::parse_geom;
use super::legend::{blank_legend, blank_strip, parse_legend, parse_legend_variants, parse_strip};
use super::value::Map;
use crate::theme::plot::PlotThemePart;
use crate::theme::{Element, Palette};

/// Blank every element slot in the plot sub-theme part, except slots
/// the document states — each sub-expansion leaves exemptions alone
/// (see `blank_per_axis`).
fn blank_plot(plot: &mut PlotThemePart) {
    blank_panel(plot);
    blank_per_axis(plot.axis.get_or_insert_with(Default::default));
    blank_legend(plot.legend.get_or_insert_with(Default::default));
    blank_strip(plot);
}

/// Blank the panel's background, border and both grid levels, except
/// slots the document states.
fn blank_panel(plot: &mut PlotThemePart) {
    if plot.panel_background.is_none() {
        plot.panel_background = Some(Element::Blank);
    }
    if plot.panel_border.is_none() {
        plot.panel_border = Some(Element::Blank);
    }
    blank_grid(plot);
}

/// Blank both grid levels' unstated channels.
fn blank_grid(plot: &mut PlotThemePart) {
    blank_per_channel(plot.panel_grid_major.get_or_insert_with(Default::default));
    blank_per_channel(plot.panel_grid_minor.get_or_insert_with(Default::default));
}

/// The `plot` section: panel chrome, axes, legends, strips and geom
/// defaults.
pub(crate) fn parse_plot(plot: &mut PlotThemePart, value: &Value, palette: &Palette) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_plot(plot);
        return Ok(());
    }
    let mut map = Map::track("plot", value)?;
    // Blank expansion runs after the sibling keys parse, so a slot
    // they state is left alone as an exemption (see `blank_plot`).
    let blank_all = map.take_bool("blank")? == Some(true);
    if let Some(v) = map.take("panel")? {
        parse_panel(plot, v, palette)?;
    }
    if let Some(v) = map.take("axis")? {
        parse_per_axis(
            plot.axis.get_or_insert_with(Default::default),
            v,
            palette,
            "plot.axis",
        )?;
    }
    if let Some(v) = map.take("legend")? {
        parse_legend(plot, v, palette, "plot.legend")?;
    }
    if let Some(v) = map.take("legend_variants")? {
        parse_legend_variants(plot, v, palette)?;
    }
    if let Some(v) = map.take("strip")? {
        parse_strip(plot, v, palette)?;
    }
    if let Some(v) = map.take("geom")? {
        let mut geom_map = Map::track("plot.geom", v)?;
        parse_geom(
            plot.geom.get_or_insert_with(Default::default),
            &mut geom_map,
            palette,
        )?;
    }
    map.finish()?;
    if blank_all {
        blank_plot(plot);
    }
    Ok(())
}

/// The `plot.panel` group: background, border and the two grid
/// levels.
fn parse_panel(plot: &mut PlotThemePart, value: &Value, palette: &Palette) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_panel(plot);
        return Ok(());
    }
    let mut map = Map::track("plot.panel", value)?;
    // Blank expansion runs after the sibling keys parse, so a slot
    // they state is left alone as an exemption.
    let blank_all = map.take_bool("blank")? == Some(true);
    if let Some(v) = map.take("background")? {
        plot.panel_background = Some(element::parse_slot(
            v,
            palette,
            "plot.panel.background",
            element::parse_rect_element,
        )?);
    }
    if let Some(v) = map.take("border")? {
        plot.panel_border = Some(element::parse_slot(
            v,
            palette,
            "plot.panel.border",
            element::parse_rect_element,
        )?);
    }
    if let Some(v) = map.take("grid")? {
        if matches!(v, Value::String(s) if s == "blank") {
            blank_grid(plot);
        } else {
            let mut grid = Map::track("plot.panel.grid", v)?;
            if let Some(major) = grid.take("major")? {
                parse_per_channel(
                    plot.panel_grid_major.get_or_insert_with(Default::default),
                    major,
                    palette,
                    "plot.panel.grid.major",
                )?;
            }
            if let Some(minor) = grid.take("minor")? {
                parse_per_channel(
                    plot.panel_grid_minor.get_or_insert_with(Default::default),
                    minor,
                    palette,
                    "plot.panel.grid.minor",
                )?;
            }
            grid.finish()?;
        }
    }
    map.finish()?;
    if blank_all {
        blank_panel(plot);
    }
    Ok(())
}
