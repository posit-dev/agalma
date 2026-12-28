//! The axis cascade and the channel / side containers: the `PerAxis`
//! cascade under `plot.axis` (`all`, `x` / `y` with `theta` / `radius`
//! aliases, and per-side nesting), the `AxisTheme` field keys a legend
//! shares, the `PerChannel` container the panel grids use and the
//! `Sided` container the strips use — plus the `blank` expanders for
//! each, which blank only the leaf layer so a stated slot stays an
//! exemption.

use serde_yaml::Value;

use super::element::{self, Sparse};
use super::error::{Result, ThemeYamlError};
use super::scalar;
use super::value::Map;
use crate::theme::element::LineElementPart;
use crate::theme::{AxisThemePart, Element, Palette, PerAxisPart, PerChannel, Sided};

/// Blank every element slot of an axis part — non-element fields
/// (lengths, locations) are inert once nothing draws.
fn blank_axis_slots(axis: &mut AxisThemePart) {
    axis.title = Some(Element::Blank);
    axis.text = Some(Element::Blank);
    axis.line = Some(Element::Blank);
    axis.ticks = Some(Element::Blank);
    axis.ticks_minor = Some(Element::Blank);
}

/// [`blank_axis_slots`], skipping slots the document states.
pub(crate) fn blank_axis_slots_conditional(axis: &mut AxisThemePart) {
    for slot in [&mut axis.title, &mut axis.text] {
        if slot.is_none() {
            *slot = Some(Element::Blank);
        }
    }
    for slot in [&mut axis.line, &mut axis.ticks, &mut axis.ticks_minor] {
        if slot.is_none() {
            *slot = Some(Element::Blank);
        }
    }
}

/// Blank a `PerAxisPart`'s unstated slots, leaf layer only. The
/// per-field cascade lets a `Blank` anywhere in the chain veto the
/// whole slot, so a leaf is left alone when the slot is stated at the
/// leaf, its channel, or `all` — otherwise the blank would silence
/// that exemption: `axis: { blank: true, x: { title: … } }` must
/// leave both `x` titles drawable.
pub(crate) fn blank_per_axis(axis: &mut PerAxisPart) {
    macro_rules! expand {
        ($($field:ident),+) => {$(
            let stated_all = axis.all.$field.is_some();
            for ch in 0..2 {
                let stated = stated_all || axis.by_channel[ch].$field.is_some();
                for cell in &mut axis.by_channel_side[ch] {
                    if !stated && cell.$field.is_none() {
                        cell.$field = Some(Element::Blank);
                    }
                }
            }
            // Channel 2 (`z`) has no side slots in the format — a
            // single rail resolves side 0 — so its blanks land on the
            // channel layer, the layer the exporter emits.
            let z = &mut axis.by_channel[2];
            if !stated_all && z.$field.is_none() {
                z.$field = Some(Element::Blank);
            }
        )+};
    }
    expand!(title, text, line, ticks, ticks_minor);
}

/// Blank one channel's unstated slots, leaf layer only — the scoped
/// form of [`blank_per_axis`] for `x: { blank: true, … }`, where a
/// slot stated at the channel layer is the exemption.
fn blank_axis_channel(axis: &mut PerAxisPart, ch: usize) {
    macro_rules! expand {
        ($($field:ident),+) => {$(
            let stated = axis.by_channel[ch].$field.is_some();
            if ch == 2 {
                // `z` has no side slots in the format — a single rail
                // resolves side 0 — so the blank lands on the channel
                // layer, the layer the exporter emits.
                if !stated {
                    axis.by_channel[ch].$field = Some(Element::Blank);
                }
            } else {
                for cell in &mut axis.by_channel_side[ch] {
                    if !stated && cell.$field.is_none() {
                        cell.$field = Some(Element::Blank);
                    }
                }
            }
        )+};
    }
    expand!(title, text, line, ticks, ticks_minor);
}

/// Blank a `PerChannel` part's unstated channels — the leaf
/// (`by_channel`) level only, for the same reason as
/// [`blank_per_axis`]: a channel whose element the document states
/// anywhere is the exemption.
pub(crate) fn blank_per_channel<P>(channel: &mut PerChannel<P>) {
    let stated_all = !matches!(channel.all, Element::Inherit);
    for slot in &mut channel.by_channel {
        if !stated_all && matches!(slot, Element::Inherit) {
            *slot = Element::Blank;
        }
    }
}

/// Blank a `Sided` part's unstated slots — the leaf
/// (`by_channel_side`) level only, for the same reason as
/// [`blank_per_axis`]: a slot stated at the leaf, its channel, or
/// `all` is the exemption and must not be vetoed.
pub(crate) fn blank_sided<P>(sided: &mut Sided<P>) {
    let stated_all = !matches!(sided.all, Element::Inherit);
    for ch in 0..2 {
        let stated = stated_all || !matches!(sided.by_channel[ch], Element::Inherit);
        for slot in &mut sided.by_channel_side[ch] {
            if !stated && matches!(slot, Element::Inherit) {
                *slot = Element::Blank;
            }
        }
    }
}

/// A `PerChannel` container — `{ all, x, y, z }` with `theta` / `radius`
/// aliases — over line-element slots.
pub(crate) fn parse_per_channel(
    channel: &mut PerChannel<LineElementPart>,
    value: &Value,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_per_channel(channel);
        return Ok(());
    }
    let mut map = Map::track(path, value)?;
    if map.take_bool("blank")? == Some(true) {
        blank_per_channel(channel);
    }
    if let Some(v) = map.take("all")? {
        channel.all = element::parse_slot(
            v,
            palette,
            &format!("{path}.all"),
            element::parse_line_element,
        )?;
    }
    let mut channel_seen = [false; 3];
    for (key, ch) in [
        ("x", 0usize),
        ("y", 1),
        ("z", 2),
        ("theta", 0),
        ("radius", 1),
    ] {
        if let Some(v) = map.take(key)? {
            if channel_seen[ch] {
                let alias = if ch == 0 {
                    "x` and `theta"
                } else {
                    "y` and `radius"
                };
                return Err(ThemeYamlError::at(
                    format!("{path}.{key}"),
                    format!("`{alias}` are aliases for the same channel — use only one"),
                ));
            }
            channel_seen[ch] = true;
            channel.by_channel[ch] = element::parse_slot(
                v,
                palette,
                &format!("{path}.{key}"),
                element::parse_line_element,
            )?;
        }
    }
    map.finish()?;
    Ok(())
}

/// A `Sided` container — `{ all, x: { top, bottom }, y: { left,
/// right } }` with `theta` / `radius` aliases and side keys accepted
/// at the top level for the "every bottom strip" case.
pub(crate) fn parse_sided<T: element::IntoPart>(
    sided: &mut Sided<T::Part>,
    value: &Value,
    palette: &Palette,
    path: &str,
    parse: impl Fn(&mut Map, &Palette, &str) -> Result<Sparse<T>> + Copy,
) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_sided(sided);
        return Ok(());
    }
    let mut map = Map::track(path, value)?;
    // Blank expansion runs after the sibling keys parse, so a slot
    // they state is left alone as an exemption (see `blank_sided`).
    let blank_all = map.take_bool("blank")? == Some(true);
    if let Some(v) = map.take("all")? {
        sided.all = element::parse_slot(v, palette, &format!("{path}.all"), parse)?;
    }
    // Channel groups: `x` takes top / bottom, `y` takes left / right.
    let mut channel_seen = [false; 2];
    for (key, ch, sides) in [
        ("x", 0usize, ["bottom", "top"]),
        ("theta", 0, ["bottom", "top"]),
        ("y", 1, ["left", "right"]),
        ("radius", 1, ["left", "right"]),
    ] {
        if let Some(v) = map.take(key)? {
            let cpath = format!("{path}.{key}");
            if channel_seen[ch] {
                let alias = if ch == 0 {
                    "x` and `theta"
                } else {
                    "y` and `radius"
                };
                return Err(ThemeYamlError::at(
                    cpath,
                    format!("`{alias}` are aliases for the same channel — use only one"),
                ));
            }
            channel_seen[ch] = true;
            let mut channel_map = Map::track(&cpath, v)?;
            for (side_idx, side_name) in sides.iter().enumerate() {
                if let Some(sv) = channel_map.take(side_name)? {
                    sided.by_channel_side[ch][side_idx] =
                        element::parse_slot(sv, palette, &format!("{cpath}.{side_name}"), parse)?;
                }
            }
            channel_map.finish()?;
        }
    }
    // Side keys at the container level are sugar for the matching
    // (channel, side) slot: bottom = (0, 0), top = (0, 1),
    // left = (1, 0), right = (1, 1).
    for (key, ch, side_idx) in [
        ("bottom", 0usize, 0usize),
        ("top", 0, 1),
        ("left", 1, 0),
        ("right", 1, 1),
    ] {
        if let Some(v) = map.take(key)? {
            sided.by_channel_side[ch][side_idx] =
                element::parse_slot(v, palette, &format!("{path}.{key}"), parse)?;
        }
    }
    map.finish()?;
    if blank_all {
        blank_sided(sided);
    }
    Ok(())
}

/// A `PerAxis` cascade — `all`, `x` / `y` (with `theta` / `radius`
/// aliases) and per-side nesting under them, with `blank` /
/// `blank: true` blanking the whole axis subtree.
pub(crate) fn parse_per_axis(
    per_axis: &mut PerAxisPart,
    value: &Value,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_per_axis(per_axis);
        return Ok(());
    }
    let mut map = Map::track(path, value)?;
    // Blank expansion runs after the sibling keys parse, so a slot
    // they state is left alone as an exemption (see `blank_per_axis`).
    let blank_all = map.take_bool("blank")? == Some(true);
    let mut blank_channels = [false; 3];
    if let Some(v) = map.take("all")? {
        parse_axis_value(&mut per_axis.all, v, palette, &format!("{path}.all"))?;
    }
    let mut channel_seen = [false; 3];
    // `z` takes no side keys: a ternary channel has a single rail,
    // resolved at side 0, so the channel layer says all there is.
    for (key, ch, sides) in [
        ("x", 0usize, ["bottom", "top"].as_slice()),
        ("theta", 0, ["bottom", "top"].as_slice()),
        ("y", 1, ["left", "right"].as_slice()),
        ("radius", 1, ["left", "right"].as_slice()),
        ("z", 2, [].as_slice()),
    ] {
        if let Some(v) = map.take(key)? {
            let cpath = format!("{path}.{key}");
            if channel_seen[ch] {
                let alias = if ch == 0 {
                    "x` and `theta"
                } else {
                    "y` and `radius"
                };
                return Err(ThemeYamlError::at(
                    cpath,
                    format!("`{alias}` are aliases for the same channel — use only one"),
                ));
            }
            channel_seen[ch] = true;
            if matches!(v, Value::String(s) if s == "blank") {
                blank_channels[ch] = true;
                continue;
            }
            let mut channel_map = Map::track(&cpath, v)?;
            if channel_map.take_bool("blank")? == Some(true) {
                blank_channels[ch] = true;
            }
            // Field keys apply to the channel layer; side keys nest
            // one level deeper.
            parse_axis_fields(
                &mut per_axis.by_channel[ch],
                &mut channel_map,
                palette,
                &cpath,
            )?;
            for (side_idx, side_name) in sides.iter().enumerate() {
                if let Some(sv) = channel_map.take(side_name)? {
                    parse_axis_value(
                        &mut per_axis.by_channel_side[ch][side_idx],
                        sv,
                        palette,
                        &format!("{cpath}.{side_name}"),
                    )?;
                }
            }
            channel_map.finish()?;
        }
    }
    map.finish()?;
    if blank_all {
        blank_per_axis(per_axis);
    } else {
        for (ch, blank) in blank_channels.iter().enumerate() {
            if *blank {
                blank_axis_channel(per_axis, ch);
            }
        }
    }
    Ok(())
}

/// An axis theme value: `blank` hides its element slots, a map parses
/// per field.
pub(crate) fn parse_axis_value(
    axis: &mut AxisThemePart,
    value: &Value,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if matches!(value, Value::String(s) if s == "blank") {
        blank_axis_slots(axis);
        return Ok(());
    }
    let mut map = Map::track(path, value)?;
    parse_axis_fields(axis, &mut map, palette, path)?;
    map.finish()?;
    Ok(())
}

/// The `AxisTheme` field keys, minus the `blank` handling of the
/// container above (a channel map shares them with its side keys).
fn parse_axis_fields(
    axis: &mut AxisThemePart,
    map: &mut Map,
    palette: &Palette,
    path: &str,
) -> Result<()> {
    if let Some(v) = map.take("title")? {
        axis.title = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.title"),
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("text")? {
        axis.text = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.text"),
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("line")? {
        axis.line = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.line"),
            element::parse_line_element,
        )?);
    }
    if let Some(v) = map.take("ticks")? {
        axis.ticks = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.ticks"),
            element::parse_line_element,
        )?);
    }
    if let Some(v) = map.take("ticks_minor")? {
        axis.ticks_minor = Some(element::parse_slot(
            v,
            palette,
            &format!("{path}.ticks_minor"),
            element::parse_line_element,
        )?);
    }
    for (key, slot) in [
        ("tick_length", &mut axis.tick_length),
        ("tick_length_minor", &mut axis.tick_length_minor),
        ("tick_gap", &mut axis.tick_gap),
        ("title_gap", &mut axis.title_gap),
    ] {
        if let Some(v) = map.take_opt(key, scalar::parse_length)? {
            *slot = Some(v);
        }
    }
    for (key, slot) in [
        ("title_location", &mut axis.title_location),
        ("label_location", &mut axis.label_location),
    ] {
        if let Some(v) = map.take_opt(key, scalar::parse_title_location)? {
            *slot = Some(v);
        }
    }
    Ok(())
}
