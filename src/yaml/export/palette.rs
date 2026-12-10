//! The `palette` section: the concrete anchors and the named-color
//! map — diffed against a base theme's palette, or spelled from a
//! part with its removals.

use super::scalar::{color_str, fmt_hex, yaml_str};
use super::{Emitter, Empty};
use crate::theme::{Palette, PalettePart};

/// The `palette` block: anchors plus the named map. A diff emits the
/// differing entries and spells removals as `none`.
pub(super) fn emit_palette(w: &mut Emitter, palette: &Palette, base: &Palette) {
    let opened = w.open_map("palette");
    if w.differs(&palette.paper, &base.paper) {
        w.scalar("paper", &format!("\"{}\"", fmt_hex(&palette.paper)));
    }
    if w.differs(&palette.ink, &base.ink) {
        w.scalar("ink", &format!("\"{}\"", fmt_hex(&palette.ink)));
    }
    if w.differs(&palette.accent, &base.accent) {
        w.scalar("accent", &format!("\"{}\"", fmt_hex(&palette.accent)));
    }
    let named_opened = w.open_map("named");
    for (name, def) in &palette.named {
        if !w.full() && base.named.get(name) == Some(def) {
            continue;
        }
        w.scalar(&yaml_str(name), &color_str(def));
    }
    if !w.full() {
        for name in base.named.keys() {
            if !palette.named.contains_key(name) {
                w.scalar(&yaml_str(name), "none");
            }
        }
    }
    w.close_map("named", named_opened, Empty::Omit);
    w.close_map("palette", opened, Empty::Omit);
}

/// The palette block of a part: anchors the part sets, named entries
/// as definitions, removals spelled `none`.
pub(super) fn emit_palette_part(w: &mut Emitter, part: &PalettePart) {
    let opened = w.open_map("palette");
    if let Some(paper) = part.paper {
        w.scalar("paper", &format!("\"{}\"", fmt_hex(&paper)));
    }
    if let Some(ink) = part.ink {
        w.scalar("ink", &format!("\"{}\"", fmt_hex(&ink)));
    }
    if let Some(accent) = part.accent {
        w.scalar("accent", &format!("\"{}\"", fmt_hex(&accent)));
    }
    let named_opened = w.open_map("named");
    for (name, def) in &part.named {
        match def {
            Some(color) => w.scalar(&yaml_str(name), &color_str(color)),
            None => w.scalar(&yaml_str(name), "none"),
        }
    }
    w.close_map("named", named_opened, Empty::Omit);
    w.close_map("palette", opened, Empty::Omit);
}
