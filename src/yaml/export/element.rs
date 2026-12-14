//! The three element types' map entries — `TextElement` (with its
//! `FontSpec`), `LineElement`, `RectElement` (with the per-side
//! `sides` block) — and the `Element<T>` slot wrapper: `inherit`,
//! `blank`, or a map diffed against the base slot's content.

use super::scalar::{
    color_str, emit_linetype, family_str, fmt_features, fmt_length, fmt_num32, linetype_inline,
    sides_shorthand, weight_str,
};
use super::{Emit, Emitter, Empty};
use crate::theme::{
    Element, FontSpec, FontStyle, Length, LineElement, LineStyle, RectElement, Rotation,
    TextElement, ThemeColor,
};
use crate::yaml::words;

/// A `FontSpec` map's entries. The feature / variation lists merge
/// per tag on load, so they emit only their contents — an emptied
/// list against a non-empty base has no spelling.
pub(super) fn emit_font_spec(w: &mut Emitter, spec: &FontSpec, base: &FontSpec) {
    w.opt_field("family", &spec.family, &base.family, |family| {
        family_str(family)
    });
    w.opt_field("weight", &spec.weight, &base.weight, |weight| {
        weight_str(weight.0)
    });
    w.opt_field("width", &spec.width, &base.width, |width| {
        words::word(words::FONT_WIDTH_WORDS, width).to_string()
    });
    w.opt_field("style", &spec.style, &base.style, |style| match style {
        FontStyle::Oblique(deg) => format!("{{ oblique: {} }}", fmt_num32(*deg)),
        upright_or_italic => words::word(words::FONT_STYLE_WORDS, upright_or_italic).to_string(),
    });
    if (w.full() || spec.features != base.features) && !spec.features.is_empty() {
        w.scalar("features", &fmt_features(&spec.features));
    }
    if (w.full() || spec.variations != base.variations) && !spec.variations.is_empty() {
        let parts: Vec<String> = spec
            .variations
            .iter()
            .map(|v| {
                let tag = String::from_utf8_lossy(&v.tag);
                format!("{tag}: {}", fmt_num32(v.value))
            })
            .collect();
        w.scalar("variations", &format!("{{ {} }}", parts.join(", ")));
    }
}

/// A `TextElement` map's entries.
pub(super) fn emit_text_element(w: &mut Emitter, el: &TextElement, base: &TextElement) {
    // An empty font spec emits nothing — `font: {}` is noise — unless
    // the base's holds fields the empty spec resets.
    let font_needed = if w.full() {
        el.font != FontSpec::default() || base.font != FontSpec::default()
    } else {
        el.font != base.font
    };
    if font_needed {
        let opened = w.open_map("font");
        emit_font_spec(w, &el.font, &base.font);
        w.close_map("font", opened, Empty::Omit);
    }
    w.color_field("color", &el.color, &base.color);
    w.opt_field("size", &el.size_pt, &base.size_pt, |l| fmt_length(*l));
    w.opt_field("align", &el.align, &base.align, |a| {
        words::word(words::HALIGN_WORDS, a).to_string()
    });
    w.opt_field("valign", &el.valign, &base.valign, |v| {
        words::word(words::VALIGN_WORDS, v).to_string()
    });
    w.opt_field("angle", &el.angle, &base.angle, |a| match a {
        Rotation::Degrees(d) => fmt_num32(*d),
        keyword => words::word(words::ROTATION_WORDS, keyword).to_string(),
    });
    w.opt_field("lineheight", &el.lineheight, &base.lineheight, |l| {
        fmt_length(*l)
    });
    w.opt_field("tracking", &el.tracking, &base.tracking, |l| fmt_length(*l));
    w.opt_field("underline", &el.underline, &base.underline, |b| {
        b.to_string()
    });
    w.opt_field(
        "strikethrough",
        &el.strikethrough,
        &base.strikethrough,
        |b| b.to_string(),
    );
    w.opt_margin_field("margin", &el.margin, &base.margin);
    w.color_field("text_stroke", &el.text_stroke, &base.text_stroke);
    w.opt_field(
        "text_linewidth",
        &el.text_linewidth_pt,
        &base.text_linewidth_pt,
        |l| fmt_length(*l),
    );
    w.opt_field("markdown", &el.markdown, &base.markdown, |b| b.to_string());
    w.opt_field(
        "filter",
        &el.filter,
        &base.filter,
        super::filter::filter_str,
    );
}

/// A `LineElement` map's entries.
pub(super) fn emit_line_element(w: &mut Emitter, el: &LineElement, base: &LineElement) {
    w.color_field("color", &el.color, &base.color);
    w.opt_field("width", &el.linewidth_pt, &base.linewidth_pt, |l| {
        fmt_length(*l)
    });
    match w.emit_field(&el.linetype, &base.linetype) {
        Emit::Set => emit_linetype(w, "linetype", el.linetype.as_ref().unwrap()),
        Emit::Reset => w.scalar("linetype", "null"),
        Emit::Skip => {}
    }
    w.opt_field("style", &el.style, &base.style, |s| {
        words::word(words::LINE_STYLE_WORDS, s).to_string()
    });
    w.opt_field("cap", &el.cap, &base.cap, |c| {
        words::word(words::CAP_WORDS, c).to_string()
    });
    w.opt_field("join", &el.join, &base.join, |j| {
        words::word(words::JOIN_WORDS, j).to_string()
    });
    w.opt_field(
        "filter",
        &el.filter,
        &base.filter,
        super::filter::filter_str,
    );
}

/// A `RectElement` map's entries, including the per-side `sides`
/// block when any border array is set. The border arrays replace
/// wholesale on load, so a *set* array round-trips exactly and needs
/// no per-side reset; clearing the whole array has no spelling.
pub(super) fn emit_rect_element(w: &mut Emitter, el: &RectElement, base: &RectElement) {
    w.color_field("fill", &el.fill, &base.fill);
    w.color_field("color", &el.color, &base.color);
    w.opt_field("width", &el.linewidth_pt, &base.linewidth_pt, |l| {
        fmt_length(*l)
    });
    match w.emit_field(&el.linetype, &base.linetype) {
        Emit::Set => emit_linetype(w, "linetype", el.linetype.as_ref().unwrap()),
        Emit::Reset => w.scalar("linetype", "null"),
        Emit::Skip => {}
    }
    w.opt_field("style", &el.style, &base.style, |s| {
        words::word(words::LINE_STYLE_WORDS, s).to_string()
    });
    w.opt_field(
        "corner_radius",
        &el.corner_radius,
        &base.corner_radius,
        |l| fmt_length(*l),
    );
    let sides_differ = w.full()
        || el.border_widths_pt != base.border_widths_pt
        || el.border_colors != base.border_colors
        || el.border_linetypes != base.border_linetypes
        || el.border_styles != base.border_styles;
    if sides_differ {
        emit_sides_block(w, el);
    }
    w.opt_field(
        "filter",
        &el.filter,
        &base.filter,
        super::filter::filter_str,
    );
}

/// The `sides` block of a `RectElement`: per-side maps for the
/// partially-set border arrays, a shorthand for an array set on all
/// four sides.
fn emit_sides_block(w: &mut Emitter, el: &RectElement) {
    if el.border_widths_pt.is_none()
        && el.border_colors.is_none()
        && el.border_linetypes.is_none()
        && el.border_styles.is_none()
    {
        return;
    }
    let opened = w.open_map("sides");
    let width_full = el
        .border_widths_pt
        .is_some_and(|a| a.iter().all(Option::is_some));
    let color_full = el
        .border_colors
        .as_ref()
        .is_some_and(|a| a.iter().all(Option::is_some));
    let linetype_full = el
        .border_linetypes
        .as_ref()
        .is_some_and(|a| a.iter().all(Option::is_some));
    let style_full = el
        .border_styles
        .as_ref()
        .is_some_and(|a| a.iter().all(Option::is_some));
    for (i, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
        let width = el.border_widths_pt.and_then(|a| a[i]);
        let color = el.border_colors.as_ref().and_then(|a| a[i].clone());
        let linetype = el.border_linetypes.as_ref().and_then(|a| a[i].clone());
        let style = el.border_styles.as_ref().and_then(|a| a[i]);
        let has = (width.is_some() && !width_full)
            || (color.is_some() && !color_full)
            || (linetype.is_some() && !linetype_full)
            || (style.is_some() && !style_full);
        if has {
            let opened = w.open_map(side);
            if let Some(v) = width.filter(|_| !width_full) {
                w.scalar("width", &fmt_length(v));
            }
            if let Some(c) = color.filter(|_| !color_full) {
                w.scalar("color", &color_str(&c));
            }
            if let Some(l) = linetype.filter(|_| !linetype_full) {
                emit_linetype(w, "linetype", &l);
            }
            if let Some(s) = style.filter(|_| !style_full) {
                w.scalar("style", words::word(words::LINE_STYLE_WORDS, &s));
            }
            w.close_map(side, opened, Empty::Omit);
        }
    }
    if let Some(a) = el.border_widths_pt.filter(|_| width_full) {
        let v = |s: Option<Length>| s.unwrap();
        w.scalar(
            "width",
            &sides_shorthand([&v(a[0]), &v(a[1]), &v(a[2]), &v(a[3])], |l| fmt_length(*l)),
        );
    }
    if let Some(a) = el.border_colors.as_ref().filter(|_| color_full) {
        let v = |s: &Option<ThemeColor>| s.clone().unwrap();
        w.scalar(
            "color",
            &sides_shorthand([&v(&a[0]), &v(&a[1]), &v(&a[2]), &v(&a[3])], |c| {
                color_str(c)
            }),
        );
    }
    if let Some(a) = el.border_linetypes.as_ref().filter(|_| linetype_full) {
        // Dash arrays have no margin-style shorthand; spell one
        // shared named pattern as a scalar, else per side.
        let shared = words::linetype_word(a[0].as_ref().unwrap()).filter(|word| {
            a.iter()
                .all(|s| words::linetype_word(s.as_ref().unwrap()) == Some(word))
        });
        match shared {
            Some(word) => w.scalar("linetype", word),
            None => {
                // Differing patterns: one `linetype` per-side
                // shorthand sequence when every pattern has an inline
                // spelling, else per-side maps.
                let inline: Option<Vec<String>> = a
                    .iter()
                    .map(|s| linetype_inline(s.as_ref().unwrap()))
                    .collect();
                match inline {
                    Some(words) if words.iter().all(|s| s == &words[0]) => {
                        // A bare `[dash, gap]` pattern would read as a
                        // per-side shorthand under `sides:`; wrap it as
                        // a one-entry shorthand instead. Words are
                        // unambiguous as a plain scalar.
                        if words[0].starts_with('[') {
                            w.scalar("linetype", &format!("[{}]", words[0]));
                        } else {
                            w.scalar("linetype", &words[0]);
                        }
                    }
                    Some(words) => {
                        w.scalar("linetype", &format!("[{}]", words.join(", ")));
                    }
                    None => {
                        for (i, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
                            let opened = w.open_map(side);
                            emit_linetype(w, "linetype", a[i].as_ref().unwrap());
                            w.close_map(side, opened, Empty::Omit);
                        }
                    }
                }
            }
        }
    }
    if let Some(a) = el.border_styles.as_ref().filter(|_| style_full) {
        let v = |s: &Option<LineStyle>| s.unwrap();
        w.scalar(
            "style",
            &sides_shorthand([&v(&a[0]), &v(&a[1]), &v(&a[2]), &v(&a[3])], |s| {
                words::word(words::LINE_STYLE_WORDS, s).to_string()
            }),
        );
    }
    w.close_map("sides", opened, Empty::Omit);
}

/// An `Element<T>` slot. `base` is the slot the loader starts from
/// (the diff base's, or `Theme::default()`'s for a full export):
///
/// - `Inherit` spells `inherit` when the base slot is anything else;
///   against an `Inherit` base it is omission, as always.
/// - `Blank` spells `blank`.
/// - `Set` spells a map (`{}` when every field is unset). The map
///   diffs against the base slot's content — or the type's empty
///   default when the base slot carries none, which is what the
///   loader cascades over in that case — so a cleared field spells
///   its reset in either mode.
pub(super) fn emit_slot<T: PartialEq + Default>(
    w: &mut Emitter,
    key: &str,
    slot: &Element<T>,
    base: &Element<T>,
    emit: impl Fn(&mut Emitter, &T, &T),
) {
    if !w.full() && slot == base {
        return;
    }
    match slot {
        Element::Inherit => {
            if !base.is_inherit() {
                w.scalar(key, "inherit");
            }
        }
        Element::Blank => w.scalar(key, "blank"),
        Element::Set(v) => {
            let opened = w.open_map(key);
            let empty;
            let b = match base.as_set() {
                Some(b) => b,
                None => {
                    empty = T::default();
                    &empty
                }
            };
            let full = w.full() || base.as_set().is_none();
            w.with_full(full, |w| emit(w, v, b));
            w.close_map(key, opened, Empty::Emit);
        }
    }
}
