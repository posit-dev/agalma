//! The `rich_text` section: the sheet's base choice, selector
//! overlays and removals, and each selector's `StyleDelta` entries.

use std::collections::BTreeMap;

use super::scalar::{
    color_str, emit_linetype, fmt_features, fmt_length_spec, fmt_lineheight_spec, fmt_num32,
    fmt_rich_margin, weight_str, yaml_str,
};
use super::{Emitter, Empty};
use crate::rich::{RichTextSheetBase, RichTextSheetPart, RichTextStyleSheet, StyleDelta};
use crate::theme::Theme;
use crate::yaml::words;

/// The `rich_text` section. A full export always spells the sheet as
/// `base: default` plus overlays (the null theme it seals against
/// carries an *empty* sheet, so omission would load one). A diff is
/// omitted when the sheet is the base's own, and otherwise emits
/// `base: inherit` — the overlay lands on the extended theme's own
/// sheet at load — plus the changed entries and `none` for removals,
/// when every changed entry overlays cleanly, and falls back to
/// `base: empty` plus the whole sheet when one doesn't (a field the
/// base sets has no removal spelling within an entry).
pub(super) fn emit_rich_text(w: &mut Emitter, theme: &Theme, base: &Theme) {
    let sheet: &RichTextStyleSheet = &theme.rich_text;
    let entries: BTreeMap<String, StyleDelta> = sheet
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    let (sheet_base, base_entries, removed): (
        RichTextSheetBase,
        Option<BTreeMap<String, StyleDelta>>,
        Vec<String>,
    ) = if w.full() {
        // A full export seals over the null theme's *empty* sheet, so
        // the document must say what the sheet builds on: the default
        // sheet, with the theme's own entries as an overlay and
        // `none` for selectors the theme dropped.
        let default_entries: BTreeMap<String, StyleDelta> = RichTextStyleSheet::new()
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let removed: Vec<String> = default_entries
            .keys()
            .filter(|k| !entries.contains_key(*k))
            .cloned()
            .collect();
        (RichTextSheetBase::Default, Some(default_entries), removed)
    } else {
        if base.rich_text == theme.rich_text {
            return;
        }
        let bases: BTreeMap<String, StyleDelta> = base
            .rich_text
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        // Every changed or added entry must be expressible as an
        // overlay over the base's: `base.overlay(target) == target`.
        let expressible = entries
            .iter()
            .all(|(name, delta)| bases.get(name).is_none_or(|b| b.overlay(delta) == *delta));
        if !expressible {
            // A field the base sets has no removal spelling within an
            // entry — spell the whole sheet over an empty base.
            (RichTextSheetBase::Empty, None, Vec::new())
        } else {
            let removed: Vec<String> = bases
                .keys()
                .filter(|k| !entries.contains_key(*k))
                .cloned()
                .collect();
            // An expressible diff overlays the extended theme's sheet
            // in place.
            (RichTextSheetBase::Inherit, Some(bases), removed)
        }
    };
    let opened = w.open_map("rich_text");
    w.scalar("base", words::word(words::SHEET_BASE_WORDS, &sheet_base));
    let opened_sel = w.open_map("selectors");
    for name in &removed {
        w.scalar(&yaml_str(name), "none");
    }
    for (name, delta) in &entries {
        let base_delta = base_entries.as_ref().and_then(|b| b.get(name));
        if base_delta == Some(delta) {
            continue;
        }
        let empty = StyleDelta::empty();
        let base_or_empty = base_delta.unwrap_or(&empty);
        let opened_entry = w.open_map(&yaml_str(name));
        w.with_full(base_delta.is_none(), |w| {
            emit_style_delta(w, delta, base_or_empty)
        });
        w.close_map(&yaml_str(name), opened_entry, Empty::Emit);
    }
    w.close_map("selectors", opened_sel, Empty::Emit);
    w.close_map("rich_text", opened, Empty::Omit);
}

/// A part's `rich_text` section, serialized from the part itself so
/// the base choice survives: `inherit` stays `inherit` (omitted, the
/// loader's default) rather than materializing over a sheet the part
/// will never see.
pub(super) fn emit_rich_text_part(w: &mut Emitter, part: &RichTextSheetPart) {
    let opened = w.open_map("rich_text");
    // `inherit` is the loader's default — omitted.
    if part.base != RichTextSheetBase::Inherit {
        w.scalar("base", words::word(words::SHEET_BASE_WORDS, &part.base));
    }
    let mut entries: Vec<(&String, &Option<StyleDelta>)> = part.entries.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let opened_sel = w.open_map("selectors");
    for (name, delta) in entries {
        match delta {
            None => w.scalar(&yaml_str(name), "none"),
            Some(d) => {
                let opened_entry = w.open_map(&yaml_str(name));
                w.with_full(true, |w| emit_style_delta(w, d, &StyleDelta::empty()));
                w.close_map(&yaml_str(name), opened_entry, Empty::Emit);
            }
        }
    }
    w.close_map("selectors", opened_sel, Empty::Omit);
    w.close_map("rich_text", opened, Empty::Emit);
}

/// A `StyleDelta`'s entries, in the parser's key order.
fn emit_style_delta(w: &mut Emitter, delta: &StyleDelta, base: &StyleDelta) {
    if w.field(&delta.family, &base.family) {
        w.scalar("family", &yaml_str(delta.family.as_ref().unwrap()));
    }
    if w.field(&delta.weight, &base.weight) {
        w.scalar("weight", &weight_str(delta.weight.unwrap()));
    }
    if w.field(&delta.italic, &base.italic) {
        w.scalar("italic", &delta.italic.unwrap().to_string());
    }
    if w.field(&delta.width, &base.width) {
        w.scalar("width", &fmt_num32(delta.width.unwrap()));
    }
    if w.field(&delta.size, &base.size) {
        w.scalar("size", &fmt_length_spec(delta.size.unwrap()));
    }
    if w.field(&delta.color, &base.color) {
        w.scalar("color", &color_str(delta.color.as_ref().unwrap()));
    }
    if w.field(&delta.tracking, &base.tracking) {
        w.scalar("tracking", &fmt_num32(delta.tracking.unwrap()));
    }
    if w.field(&delta.underline, &base.underline) {
        w.scalar("underline", &delta.underline.unwrap().to_string());
    }
    if w.field(&delta.strikethrough, &base.strikethrough) {
        w.scalar("strikethrough", &delta.strikethrough.unwrap().to_string());
    }
    if w.field(&delta.baseline, &base.baseline) {
        w.scalar("baseline", &fmt_length_spec(delta.baseline.unwrap()));
    }
    if w.field(&delta.text_stroke, &base.text_stroke) {
        w.scalar(
            "text_stroke",
            &color_str(delta.text_stroke.as_ref().unwrap()),
        );
    }
    if w.field(&delta.text_stroke_width, &base.text_stroke_width) {
        w.scalar(
            "text_stroke_width",
            &fmt_length_spec(delta.text_stroke_width.unwrap()),
        );
    }
    if w.field(&delta.features, &base.features) {
        w.scalar("features", &fmt_features(delta.features.as_ref().unwrap()));
    }
    if w.field(&delta.lineheight, &base.lineheight) {
        w.scalar(
            "lineheight",
            &fmt_lineheight_spec(delta.lineheight.unwrap()),
        );
    }
    if w.field(&delta.align, &base.align) {
        w.scalar(
            "align",
            words::word(words::HALIGN_WORDS, delta.align.as_ref().unwrap()),
        );
    }
    if w.field(&delta.text_direction, &base.text_direction) {
        w.scalar(
            "text_direction",
            words::word(
                words::TEXT_DIRECTION_WORDS,
                delta.text_direction.as_ref().unwrap(),
            ),
        );
    }
    if w.field(&delta.indent, &base.indent) {
        w.scalar("indent", &fmt_length_spec(delta.indent.unwrap()));
    }
    if w.field(&delta.hanging, &base.hanging) {
        w.scalar("hanging", &fmt_length_spec(delta.hanging.unwrap()));
    }
    if w.field(&delta.margin, &base.margin) {
        w.scalar("margin", &fmt_rich_margin(delta.margin.unwrap()));
    }
    if w.field(&delta.padding, &base.padding) {
        w.scalar("padding", &fmt_rich_margin(delta.padding.unwrap()));
    }
    if w.field(&delta.background, &base.background) {
        w.scalar("background", &color_str(delta.background.as_ref().unwrap()));
    }
    if w.field(&delta.border_color, &base.border_color) {
        w.scalar(
            "border_color",
            &color_str(delta.border_color.as_ref().unwrap()),
        );
    }
    if w.field(&delta.border_width, &base.border_width) {
        w.scalar(
            "border_width",
            &fmt_rich_margin(delta.border_width.unwrap()),
        );
    }
    if w.field(&delta.border_radius, &base.border_radius) {
        w.scalar(
            "border_radius",
            &fmt_length_spec(delta.border_radius.unwrap()),
        );
    }
    if w.field(&delta.border_type, &base.border_type) {
        emit_linetype(w, "border_type", delta.border_type.as_ref().unwrap());
    }
    if w.field(&delta.filter, &base.filter) {
        w.scalar(
            "filter",
            &super::filter::filter_str(delta.filter.as_ref().unwrap()),
        );
    }
    if w.field(&delta.bullet, &base.bullet) {
        let parts: Vec<String> = delta
            .bullet
            .as_ref()
            .unwrap()
            .iter()
            .map(|b| yaml_str(b))
            .collect();
        w.scalar("bullet", &format!("[{}]", parts.join(", ")));
    }
    if (w.full() || delta.skip_inherit != base.skip_inherit) && !delta.skip_inherit.is_empty() {
        let names: Vec<&str> = words::STYLE_FIELD_WORDS
            .iter()
            .filter(|(_, v)| delta.skip_inherit.contains(*v))
            .map(|(n, _)| *n)
            .collect();
        w.scalar("skip_inherit", &format!("[{}]", names.join(", ")));
    }
}
