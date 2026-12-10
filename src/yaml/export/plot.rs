//! The `plot` section: the panel group (background, border and the
//! two grid levels) and the dispatch to the axis, legend, strip and
//! geom emitters.

use super::axis::{emit_per_axis, emit_per_channel};
use super::element::{emit_rect_element, emit_slot};
use super::geom::emit_geom;
use super::legend::{emit_legend, emit_legend_variants, emit_strip};
use super::{Emitter, Empty};
use crate::theme::plot::PlotTheme;

/// The `plot` section: panel chrome, axes, legends, strips and geom
/// defaults.
pub(super) fn emit_plot(w: &mut Emitter, plot: &PlotTheme, b: &PlotTheme) {
    emit_panel(w, plot, b);
    if w.differs(&plot.axis, &b.axis) {
        emit_per_axis(w, &plot.axis, &b.axis);
    }
    emit_legend(w, plot, b);
    emit_legend_variants(w, plot, b);
    emit_strip(w, plot, b);
    if w.differs(&plot.geom, &b.geom) {
        emit_geom(w, &plot.geom, &b.geom);
    }
}

/// The `plot.panel` group: background, border and the two grid
/// levels.
fn emit_panel(w: &mut Emitter, plot: &PlotTheme, b: &PlotTheme) {
    let panel_differs = w.full()
        || plot.panel_background != b.panel_background
        || plot.panel_border != b.panel_border
        || plot.panel_grid_major != b.panel_grid_major
        || plot.panel_grid_minor != b.panel_grid_minor;
    if panel_differs {
        let opened = w.open_map("panel");
        emit_slot(
            w,
            "background",
            &plot.panel_background,
            &b.panel_background,
            emit_rect_element,
        );
        emit_slot(
            w,
            "border",
            &plot.panel_border,
            &b.panel_border,
            emit_rect_element,
        );
        if w.full()
            || plot.panel_grid_major != b.panel_grid_major
            || plot.panel_grid_minor != b.panel_grid_minor
        {
            let opened = w.open_map("grid");
            emit_per_channel(w, "major", &plot.panel_grid_major, &b.panel_grid_major);
            emit_per_channel(w, "minor", &plot.panel_grid_minor, &b.panel_grid_minor);
            w.close_map("grid", opened, Empty::Omit);
        }
        w.close_map("panel", opened, Empty::Omit);
    }
}
