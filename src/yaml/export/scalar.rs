//! Value spellings: numbers, quoted strings, colors, lengths, the
//! margin shorthand, linetypes, font weights and families, and
//! OpenType feature maps — the inverse of the loader's scalar
//! micro-grammars, shared by every subtree emitter.

use std::sync::Arc;

use zygos::color::{Color, ColorSpace};

use super::Emitter;
use crate::font::{FontFamilyEntry, FontFeature};
use crate::rich::length::{LengthSpec, LineHeightSpec, RichMargin};
use crate::style::LinetypeStep;
use crate::theme::{Length, Margin, MarginPart, ThemeColor};
use crate::yaml::words;

/// An `f64` in its shortest round-trip spelling, with `-0` normalized.
pub(super) fn fmt_num(v: f64) -> String {
    if v == 0.0 {
        "0".to_string()
    } else {
        format!("{v}")
    }
}

/// An `f32` in its shortest round-trip spelling (shortest for `f32`
/// parses back through `f64` exactly).
pub(super) fn fmt_num32(v: f32) -> String {
    if v == 0.0 {
        "0".to_string()
    } else {
        format!("{v}")
    }
}

/// A plain YAML scalar for `s`, double-quoted when the content would
/// otherwise misparse: indicator characters, `: `, a comment start,
/// a YAML bool / null word, or a number lookalike. Flow indicators
/// (`,[]{}`) quote anywhere in the string, not just at the start —
/// this is also what emits the entries of inline lists, where they
/// would split the value.
pub(super) fn yaml_str(s: &str) -> String {
    let bare_ok = !s.is_empty()
        && !s.starts_with(|c: char| "#*&!|>%@`\"'?,[]{}".contains(c))
        && !s.contains(['[', ']', '{', '}', ','])
        && !s.contains(": ")
        && !s.contains(" #")
        && s.trim() == s
        && !matches!(
            s,
            "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~"
        )
        && s.parse::<f64>().is_err();
    if bare_ok {
        s.to_string()
    } else {
        let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    }
}

/// A color expression scalar — quoted when it holds a `#` (hex), the
/// one character a block-context plain scalar cannot start with.
pub(super) fn color_str(color: &ThemeColor) -> String {
    let s = fmt_color(color);
    if s.contains('#') {
        format!("\"{s}\"")
    } else {
        s
    }
}

/// A `ThemeColor` in the color grammar: anchors and named entries as
/// bare words, `mix` / `alpha` / `named` calls, hex for `Fixed`.
pub(super) fn fmt_color(color: &ThemeColor) -> String {
    match color {
        ThemeColor::Paper => "paper".to_string(),
        ThemeColor::Ink => "ink".to_string(),
        ThemeColor::Accent => "accent".to_string(),
        ThemeColor::Named(name) => {
            // Anchor and keyword words shadow a named entry at parse
            // time; those spell with the explicit function.
            if matches!(
                name.as_str(),
                "paper" | "ink" | "accent" | "none" | "mix" | "alpha" | "contrast" | "named"
            ) {
                format!("named({name})")
            } else {
                name.clone()
            }
        }
        ThemeColor::Fixed(c) => fmt_hex(c),
        ThemeColor::Mix(a, b, t, space) => {
            let mut s = format!("mix({}, {}, {}", fmt_color(a), fmt_color(b), fmt_num(*t));
            // `srgb` is the default the loader reads an omitted space as.
            if *space != ColorSpace::Srgb {
                s.push_str(", ");
                s.push_str(words::word(words::COLOR_SPACE_WORDS, space));
            }
            s.push(')');
            s
        }
        ThemeColor::Alpha(inner, a) => format!("alpha({}, {})", fmt_color(inner), fmt_num32(*a)),
        ThemeColor::Contrast(a, b) => format!("contrast({}, {})", fmt_color(a), fmt_color(b)),
    }
}

/// A concrete color as 8-bit hex — `#rrggbb`, or `#rrggbbaa` when
/// the alpha channel isn't opaque.
pub(super) fn fmt_hex(c: &Color) -> String {
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b, a] = c.components;
    if byte(a) == 255 {
        format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
    } else {
        format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            byte(r),
            byte(g),
            byte(b),
            byte(a)
        )
    }
}

/// A theme `Length`: `Npt` absolute, `Nx` relative, an anchored
/// reference (`text.size`, `0.5 * line.width`), bare `0` for a zero of
/// either unit (zero needs no unit).
pub(super) fn fmt_length(l: Length) -> String {
    match l {
        Length::Abs(0.0) => "0".to_string(),
        Length::Abs(v) => format!("{}pt", fmt_num(v)),
        Length::Rel(m) => format!("{}x", fmt_num(m)),
        Length::Anchored(a, 1.0) => words::word(words::ANCHOR_WORDS, &a).to_string(),
        Length::Anchored(a, m) => {
            format!("{} * {}", fmt_num(m), words::word(words::ANCHOR_WORDS, &a))
        }
    }
}

/// A rich-text `LengthSpec`, the four-way length model.
pub(super) fn fmt_length_spec(l: LengthSpec) -> String {
    match l {
        LengthSpec::Pt(v) => format!("{}pt", fmt_num(v)),
        LengthSpec::Relative(m) => format!("{}x", fmt_num(m)),
        LengthSpec::Em(m) => format!("{}em", fmt_num(m)),
        LengthSpec::Rem(m) => format!("{}rem", fmt_num(m)),
    }
}

/// A rich-text `LineHeightSpec`: a bare multiplier, `Npt` or `Nx`.
pub(super) fn fmt_lineheight_spec(l: LineHeightSpec) -> String {
    match l {
        LineHeightSpec::Mult(m) => fmt_num(m),
        LineHeightSpec::Relative(m) => format!("{}x", fmt_num(m)),
        LineHeightSpec::Pt(v) => format!("{}pt", fmt_num(v)),
    }
}

/// The CSS margin shorthand for four sides, collapsing to the
/// shortest equivalent form.
pub(super) fn sides_shorthand<T: PartialEq>(sides: [&T; 4], one: impl Fn(&T) -> String) -> String {
    let [t, r, b, l] = sides;
    if t == b && r == l {
        if t == r {
            one(t)
        } else {
            format!("[{}, {}]", one(t), one(r))
        }
    } else if r == l {
        format!("[{}, {}, {}]", one(t), one(r), one(b))
    } else {
        format!("[{}, {}, {}, {}]", one(t), one(r), one(b), one(l))
    }
}

/// A concrete `Margin` as the shortest shorthand.
pub(super) fn fmt_margin(m: Margin) -> String {
    sides_shorthand([&m.top, &m.right, &m.bottom, &m.left], |l| fmt_length(*l))
}

/// A `MarginPart` as the shortest shorthand; unset sides spell
/// `inherit`, which forces the four-entry form.
pub(super) fn fmt_margin_part(p: MarginPart) -> String {
    let side = |s: Option<Length>| s.map(fmt_length).unwrap_or_else(|| "inherit".to_string());
    let all = [p.top, p.right, p.bottom, p.left];
    if all.iter().all(Option::is_some) {
        let v = |s: Option<Length>| s.unwrap();
        sides_shorthand([&v(p.top), &v(p.right), &v(p.bottom), &v(p.left)], |l| {
            fmt_length(*l)
        })
    } else {
        format!(
            "[{}, {}, {}, {}]",
            side(p.top),
            side(p.right),
            side(p.bottom),
            side(p.left)
        )
    }
}

/// A concrete `RichMargin` as the shortest shorthand.
pub(super) fn fmt_rich_margin(m: RichMargin) -> String {
    sides_shorthand([&m.top, &m.right, &m.bottom, &m.left], |l| {
        fmt_length_spec(*l)
    })
}

/// The word for a named linetype when `steps` matches one, else the
/// step list: a plain alternating `[dash, gap, …]` when the pattern
/// allows, or a block sequence of step maps.
pub(super) fn emit_linetype(w: &mut Emitter, key: &str, steps: &Arc<[LinetypeStep]>) {
    if let Some(inline) = linetype_inline(steps) {
        w.scalar(key, &inline);
        return;
    }
    // A pattern with marker steps or non-alternating runs spells as
    // a block sequence of step maps.
    w.line(&format!("{key}:"));
    w.indent += 1;
    for step in steps.iter() {
        match step {
            LinetypeStep::Dash(v) => w.line(&format!("- dash: {}", fmt_num(*v))),
            LinetypeStep::Gap(v) => w.line(&format!("- gap: {}", fmt_num(*v))),
            LinetypeStep::Marker(name) => w.line(&format!("- marker: {}", yaml_str(name))),
        }
    }
    w.indent -= 1;
}

/// The inline spelling for `steps` — the `solid` word, a named
/// pattern, or a `[dash, gap, …]` sequence — or `None` when the
/// pattern has marker steps or non-alternating runs, which only the
/// block-sequence form expresses.
pub(super) fn linetype_inline(steps: &Arc<[LinetypeStep]>) -> Option<String> {
    if let Some(word) = words::linetype_word(steps) {
        return Some(word.to_string());
    }
    let plain = steps
        .iter()
        .enumerate()
        .all(|(i, s)| matches!(s, LinetypeStep::Dash(_)) == (i % 2 == 0));
    if !plain {
        return None;
    }
    let parts: Vec<String> = steps
        .iter()
        .map(|s| match s {
            LinetypeStep::Dash(v) | LinetypeStep::Gap(v) => fmt_num(*v),
            LinetypeStep::Marker(_) => unreachable!(),
        })
        .collect();
    Some(format!("[{}]", parts.join(", ")))
}

/// A font weight: its CSS name for the nine standard values, the
/// bare number otherwise.
pub(super) fn weight_str(w: u16) -> String {
    match words::word_of(words::FONT_WEIGHT_WORDS, &w) {
        Some(name) => name.to_string(),
        None => w.to_string(),
    }
}

/// A family fallback chain: a lone generic category as its bare word,
/// anything else as a flow list of names and generic words.
pub(super) fn family_str(family: &[FontFamilyEntry]) -> String {
    if let [FontFamilyEntry::Generic(kind)] = family {
        return words::word(words::GENERIC_FAMILY_WORDS, kind).to_string();
    }
    let parts: Vec<String> = family
        .iter()
        .map(|e| match e {
            FontFamilyEntry::Named(n) => yaml_str(n),
            FontFamilyEntry::Generic(kind) => {
                words::word(words::GENERIC_FAMILY_WORDS, kind).to_string()
            }
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

/// An optional scalar: `fmt`'s spelling of the value, or `null` —
/// clear back to the draw-time format constant — when unset.
pub(super) fn opt<T>(v: &Option<T>, fmt: impl FnOnce(&T) -> String) -> String {
    match v {
        Some(v) => fmt(v),
        None => "null".to_string(),
    }
}

/// An absolute pt value with its unit.
pub(super) fn fmt_pt(v: &f64) -> String {
    format!("{}pt", fmt_num(*v))
}

/// An OpenType feature list as a flow map — `{ liga: false, ss01: true,
/// cv05: 3 }`, booleans for the 0 / 1 on-off values.
pub(super) fn fmt_features(features: &[FontFeature]) -> String {
    let parts: Vec<String> = features
        .iter()
        .map(|f| {
            let tag = String::from_utf8_lossy(&f.tag);
            let value = match f.value {
                0 => "false".to_string(),
                1 => "true".to_string(),
                n => n.to_string(),
            };
            format!("{tag}: {value}")
        })
        .collect();
    format!("{{ {} }}", parts.join(", "))
}
