//! The axis cascade and the channel / side containers: `AxisTheme`
//! entries (shared with the legend's axis), the `plot.axis` `PerAxis`
//! cascade, the `PerChannel` grid levels and the `Sided` strip
//! containers.

use super::element::{emit_line_element, emit_slot, emit_text_element};
use super::scalar::fmt_length;
use super::{Emitter, Empty};
use crate::theme::{AxisTheme, Element, LineElement, PerAxis, PerChannel, Sided};
use crate::yaml::words;

/// An `AxisTheme`'s entries: the five element slots plus the typed
/// length / location fields.
pub(super) fn emit_axis_theme(w: &mut Emitter, axis: &AxisTheme, base: &AxisTheme) {
    emit_slot(w, "title", &axis.title, &base.title, emit_text_element);
    emit_slot(w, "text", &axis.text, &base.text, emit_text_element);
    emit_slot(w, "line", &axis.line, &base.line, emit_line_element);
    emit_slot(w, "ticks", &axis.ticks, &base.ticks, emit_line_element);
    emit_slot(
        w,
        "ticks_minor",
        &axis.ticks_minor,
        &base.ticks_minor,
        emit_line_element,
    );
    for (key, curr, b) in [
        ("tick_length", &axis.tick_length, &base.tick_length),
        (
            "tick_length_minor",
            &axis.tick_length_minor,
            &base.tick_length_minor,
        ),
        ("tick_gap", &axis.tick_gap, &base.tick_gap),
        ("title_gap", &axis.title_gap, &base.title_gap),
    ] {
        w.opt_field(key, curr, b, |l| fmt_length(*l));
    }
    w.opt_field(
        "title_location",
        &axis.title_location,
        &base.title_location,
        |l| words::word(words::TITLE_LOCATION_WORDS, l).to_string(),
    );
    w.opt_field(
        "label_location",
        &axis.label_location,
        &base.label_location,
        |l| words::word(words::TITLE_LOCATION_WORDS, l).to_string(),
    );
}

/// Whether an `AxisTheme` carries anything — every slot `Inherit`,
/// every typed field `None`.
fn axis_is_empty(axis: &AxisTheme) -> bool {
    *axis == AxisTheme::default()
}

/// The `plot.axis` cascade: `all`, then per-channel maps with their
/// side keys.
pub(super) fn emit_per_axis(w: &mut Emitter, axis: &PerAxis, base: &PerAxis) {
    let opened = w.open_map("axis");
    {
        let opened = w.open_map("all");
        emit_axis_theme(w, &axis.all, &base.all);
        w.close_map("all", opened, Empty::Emit);
    }
    // `z` emits no side keys: a ternary channel has a single rail,
    // resolved at side 0, so the channel layer says all there is.
    for (key, ch, sides) in [
        ("x", 0usize, ["bottom", "top"].as_slice()),
        ("y", 1, ["left", "right"].as_slice()),
        ("z", 2, [].as_slice()),
    ] {
        let by_ch = &axis.by_channel[ch];
        let by_cs = &axis.by_channel_side[ch];
        let ch_needed = (w.full() || by_ch != &base.by_channel[ch]) && !axis_is_empty(by_ch);
        let sides_needed = (w.full() || by_cs != &base.by_channel_side[ch])
            && by_cs.iter().any(|s| !axis_is_empty(s));
        if ch_needed || sides_needed {
            let opened = w.open_map(key);
            if ch_needed {
                emit_axis_theme(w, by_ch, &base.by_channel[ch]);
            }
            for (si, side) in sides.iter().enumerate() {
                let side_needed = (w.full() || by_cs[si] != base.by_channel_side[ch][si])
                    && !axis_is_empty(&by_cs[si]);
                if side_needed {
                    let opened = w.open_map(side);
                    emit_axis_theme(w, &by_cs[si], &base.by_channel_side[ch][si]);
                    w.close_map(side, opened, Empty::Emit);
                }
            }
            w.close_map(key, opened, Empty::Omit);
        }
    }
    w.close_map("axis", opened, Empty::Omit);
}

/// A `PerChannel<LineElement>` (the grid levels): `all` plus `x` /
/// `y` / `z`.
pub(super) fn emit_per_channel(
    w: &mut Emitter,
    key: &str,
    channel: &PerChannel<LineElement>,
    base: &PerChannel<LineElement>,
) {
    if !w.full() && channel == base {
        return;
    }
    let opened = w.open_map(key);
    emit_slot(w, "all", &channel.all, &base.all, emit_line_element);
    for (key, i) in [("x", 0usize), ("y", 1), ("z", 2)] {
        emit_slot(
            w,
            key,
            &channel.by_channel[i],
            &base.by_channel[i],
            emit_line_element,
        );
    }
    w.close_map(key, opened, Empty::Omit);
}

/// A `Sided<T>` (strip background / text): `all` plus per-channel
/// maps carrying the side keys. `Sided::by_channel` has no spelling
/// in the format — the loader only ever writes `all` and the
/// per-(channel, side) leaves — so only those emit.
pub(super) fn emit_sided<T: PartialEq + Default>(
    w: &mut Emitter,
    key: &str,
    sided: &Sided<T>,
    base: &Sided<T>,
    emit: impl Fn(&mut Emitter, &T, &T) + Copy,
) {
    if !w.full() && sided == base {
        return;
    }
    let opened = w.open_map(key);
    emit_slot(w, "all", &sided.all, &base.all, emit);
    for (ckey, ch, sides) in [
        ("x", 0usize, ["bottom", "top"]),
        ("y", 1, ["left", "right"]),
    ] {
        let channel_needed = (w.full() || sided.by_channel_side[ch] != base.by_channel_side[ch])
            && sided.by_channel_side[ch]
                .iter()
                .any(|s| !matches!(s, Element::Inherit));
        if channel_needed {
            let opened = w.open_map(ckey);
            for (si, side) in sides.iter().enumerate() {
                emit_slot(
                    w,
                    side,
                    &sided.by_channel_side[ch][si],
                    &base.by_channel_side[ch][si],
                    emit,
                );
            }
            w.close_map(ckey, opened, Empty::Omit);
        }
    }
    w.close_map(key, opened, Empty::Omit);
}
