//! The `scales` section: each scale kind (color, shape, linetype,
//! alpha, size, linewidth) emits its `discrete` / `continuous`
//! sequences, inline lists where the spelling allows — a cleared
//! sequence spells `null`.

use std::sync::Arc;

use super::scalar::{fmt_color, fmt_length, fmt_num, fmt_num32, linetype_inline, yaml_str};
use super::{Emit, Emitter, Empty};
use crate::length::Length;
use crate::style::LinetypeStep;
use crate::theme::{ScaleDefaults, ThemeColor};

/// An inline `[a, b, c]` list of colors. Entries holding a flow
/// indicator (a `mix` / `alpha` call's commas) quote, or the flow
/// sequence would split them on re-load.
fn color_seq_str(seq: &[ThemeColor]) -> String {
    let parts: Vec<String> = seq
        .iter()
        .map(|c| {
            let s = fmt_color(c);
            if s.contains(['#', ',', '[', ']', '{', '}']) {
                format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
            } else {
                s
            }
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

/// An inline `[a, b, c]` list of shape-registry names.
fn shape_seq_str(seq: &[Arc<str>]) -> String {
    let parts: Vec<String> = seq.iter().map(|s| yaml_str(s)).collect();
    format!("[{}]", parts.join(", "))
}

/// An inline `[a, b, c]` list of alpha values.
fn alpha_seq_str(seq: &[f32]) -> String {
    let parts: Vec<String> = seq.iter().map(|a| fmt_num32(*a)).collect();
    format!("[{}]", parts.join(", "))
}

/// An inline `[a, b, c]` list of lengths (anchored spellings hold no
/// flow indicators, so no quoting is needed).
fn length_seq_str(seq: &[Length]) -> String {
    let parts: Vec<String> = seq.iter().map(|l| fmt_length(*l)).collect();
    format!("[{}]", parts.join(", "))
}

/// A sequence of linetypes: the inline list when every entry spells
/// inline, else a block sequence — a word / inline steps per entry
/// where possible, a nested step-map sequence for the patterns only
/// that form expresses.
fn emit_linetype_seq(
    w: &mut Emitter,
    key: &str,
    seq: &[Arc<[LinetypeStep]>],
    inline: impl Fn() -> Option<String>,
) {
    if let Some(s) = inline() {
        w.scalar(key, &s);
        return;
    }
    w.line(&format!("{key}:"));
    w.indent += 1;
    for steps in seq {
        if let Some(s) = linetype_inline(steps) {
            w.line(&format!("- {s}"));
            continue;
        }
        w.line("-");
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
    w.indent -= 1;
}

/// The inline spelling of a linetype sequence, when every entry has
/// one.
fn linetype_seq_str(seq: &[Arc<[LinetypeStep]>]) -> Option<String> {
    let parts: Option<Vec<String>> = seq.iter().map(linetype_inline).collect();
    Some(format!("[{}]", parts?.join(", ")))
}

/// One sequence field: its inline spelling when set and differing
/// (or a block list for the linetypes that need it), `null` when
/// cleared against a base that sets it.
macro_rules! seq_field {
    ($w:ident, $key:literal, $curr:expr, $base:expr, $emit:expr) => {
        match $w.emit_field($curr, $base) {
            Emit::Set => {
                let seq: &Vec<_> = $curr.as_ref().unwrap();
                #[allow(clippy::redundant_closure_call)]
                ($emit)($w, $key, seq);
            }
            Emit::Reset => $w.scalar($key, "null"),
            Emit::Skip => {}
        }
    };
}

/// The whole `scales` map's contents (`scales:` itself is opened by
/// the caller when the section differs from the base's).
pub(super) fn emit_scales(w: &mut Emitter, curr: &ScaleDefaults, base: &ScaleDefaults) {
    if w.differs(&curr.color, &base.color) {
        let opened = w.open_map("color");
        seq_field!(
            w,
            "discrete",
            &curr.color.discrete,
            &base.color.discrete,
            |w: &mut Emitter, key: &str, seq: &Vec<ThemeColor>| w.scalar(key, &color_seq_str(seq))
        );
        seq_field!(
            w,
            "continuous",
            &curr.color.continuous,
            &base.color.continuous,
            |w: &mut Emitter, key: &str, seq: &Vec<ThemeColor>| w.scalar(key, &color_seq_str(seq))
        );
        w.close_map("color", opened, Empty::Emit);
    }
    if w.differs(&curr.shape, &base.shape) {
        let opened = w.open_map("shape");
        seq_field!(
            w,
            "discrete",
            &curr.shape.discrete,
            &base.shape.discrete,
            |w: &mut Emitter, key: &str, seq: &Vec<Arc<str>>| w.scalar(key, &shape_seq_str(seq))
        );
        seq_field!(
            w,
            "continuous",
            &curr.shape.continuous,
            &base.shape.continuous,
            |w: &mut Emitter, key: &str, seq: &Vec<Arc<str>>| w.scalar(key, &shape_seq_str(seq))
        );
        w.close_map("shape", opened, Empty::Emit);
    }
    if w.differs(&curr.linetype, &base.linetype) {
        let opened = w.open_map("linetype");
        seq_field!(
            w,
            "discrete",
            &curr.linetype.discrete,
            &base.linetype.discrete,
            |w: &mut Emitter, key: &str, seq: &Vec<Arc<[LinetypeStep]>>| {
                emit_linetype_seq(w, key, seq, || linetype_seq_str(seq))
            }
        );
        seq_field!(
            w,
            "continuous",
            &curr.linetype.continuous,
            &base.linetype.continuous,
            |w: &mut Emitter, key: &str, seq: &Vec<Arc<[LinetypeStep]>>| {
                emit_linetype_seq(w, key, seq, || linetype_seq_str(seq))
            }
        );
        w.close_map("linetype", opened, Empty::Emit);
    }
    if w.differs(&curr.alpha, &base.alpha) {
        let opened = w.open_map("alpha");
        seq_field!(
            w,
            "discrete",
            &curr.alpha.discrete,
            &base.alpha.discrete,
            |w: &mut Emitter, key: &str, seq: &Vec<f32>| w.scalar(key, &alpha_seq_str(seq))
        );
        seq_field!(
            w,
            "continuous",
            &curr.alpha.continuous,
            &base.alpha.continuous,
            |w: &mut Emitter, key: &str, seq: &Vec<f32>| w.scalar(key, &alpha_seq_str(seq))
        );
        w.close_map("alpha", opened, Empty::Emit);
    }
    if w.differs(&curr.size, &base.size) {
        let opened = w.open_map("size");
        seq_field!(
            w,
            "discrete",
            &curr.size.discrete,
            &base.size.discrete,
            |w: &mut Emitter, key: &str, seq: &Vec<Length>| w.scalar(key, &length_seq_str(seq))
        );
        seq_field!(
            w,
            "continuous",
            &curr.size.continuous,
            &base.size.continuous,
            |w: &mut Emitter, key: &str, seq: &Vec<Length>| w.scalar(key, &length_seq_str(seq))
        );
        w.close_map("size", opened, Empty::Emit);
    }
    if w.differs(&curr.linewidth, &base.linewidth) {
        let opened = w.open_map("linewidth");
        seq_field!(
            w,
            "discrete",
            &curr.linewidth.discrete,
            &base.linewidth.discrete,
            |w: &mut Emitter, key: &str, seq: &Vec<Length>| w.scalar(key, &length_seq_str(seq))
        );
        seq_field!(
            w,
            "continuous",
            &curr.linewidth.continuous,
            &base.linewidth.continuous,
            |w: &mut Emitter, key: &str, seq: &Vec<Length>| w.scalar(key, &length_seq_str(seq))
        );
        w.close_map("linewidth", opened, Empty::Emit);
    }
}
