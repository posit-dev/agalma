//! Theme → YAML export: [`export_theme`] (full, self-contained,
//! sealed `complete: true`), [`export_theme_diff`] (a sparse overlay
//! emitted with `extends`), [`export_theme_part_diff`] (the same
//! difference as a part document naming no base) and
//! [`export_theme_part`] (a sparse part document), per the "Export"
//! note in `docs/theme-yaml.md`.
//!
//! All shapes load back through [`load_theme`](super::load_theme) /
//! [`load_theme_part`](super::load_theme_part); a full export of a
//! theme built from a built-in variant round-trips to an equal
//! `Theme`, and a diff round-trips the tweaks a GUI editor makes.
//! Emission is in canonical key order with the default-theme
//! serialization in the spec as the layout reference. Three losses
//! are inherent to the format, not the exporter:
//!
//! - Concrete colors emit as 8-bit hex; a `Color` that isn't exactly
//!   8-bit representable quantizes on re-load (the default palette's
//!   `accent` is the one such color in the built-ins).
//! - A cleared *field* spells `null` (`none` on a color) and loads
//!   back to `None` — with two boundaries, both fields that merge
//!   rather than replace on load: a `RectElement`'s per-side border
//!   arrays (a set array replaces wholesale and round-trips; clearing
//!   the whole array has no spelling) and a `FontSpec`'s feature /
//!   variation lists (per-tag merge, so removing a tag the base sets
//!   has no spelling).
//! - Comments are not preserved: an export regenerates the file from
//!   the resolved values.
//!
//! Emission runs through an [`Emitter`]: the YAML buffer plus the
//! [`Mode`] — full or diff — the current subtree emits in. The
//! per-subtree emitters live beside this module on the same boundaries
//! as the loader's section parsers: `palette`, `element` (the three
//! element types and the `Element<T>` slot), `axis` (the axis cascade
//! and the channel / side containers), `plot`, `legend` (with the
//! strips), `geom`, `table` and `rich`; `scalar` holds the value
//! spellings they share.

mod axis;
mod element;
pub(super) mod filter;
mod geom;
mod legend;
mod palette;
mod plot;
mod rich;
mod scalar;
mod scales;
mod table;

use super::words;
use crate::theme::{Length, Margin, MarginPart, Theme, ThemeColor, ThemePart};

use element::{emit_line_element, emit_rect_element, emit_slot, emit_text_element};
use palette::{emit_palette, emit_palette_part};
use rich::{emit_rich_text, emit_rich_text_part};
use scalar::{color_str, fmt_margin, fmt_margin_part, yaml_str};

/// Serialize `theme` as a self-contained YAML theme document: every
/// slot spelled out, sealed with `complete: true` rather than an
/// `extends`. This is the shape a GUI theme editor writes for
/// round-tripping — loading the output merges over [`Theme::null`],
/// which the full spelling reproduces exactly.
pub fn export_theme(theme: &Theme) -> String {
    let mut w = Emitter::new(Mode::Full);
    w.scalar("api_version", super::API_VERSION);
    w.scalar("complete", "true");
    emit_theme(&mut w, theme, &Theme::default(), None);
    w.out
}

/// Serialize a theme part as a sparse YAML document: what the part
/// states, nothing more — no `extends`, no `complete`. Loading the
/// output hands back an equivalent part.
///
/// Three target-relative states do not survive the round trip:
/// `inherit` slot spellings and field clears (`null` / `none`), which
/// say something about a base the part cannot see — over the null
/// theme they are no-ops — and legend-variant removals, which are
/// no-ops there for the same reason. Explicit zeroed margins inside
/// sub-theme sections (`table` paddings, `legend` margins) share the
/// limitation.
pub fn export_theme_part(part: &ThemePart) -> String {
    let mut w = Emitter::new(Mode::Diff);
    w.scalar("api_version", super::API_VERSION);
    let mut first = true;
    if let Some(palette) = &part.palette {
        w.section(&mut first, |w| emit_palette_part(w, palette));
    }
    // The root margins come from the part itself, where explicitly
    // zeroed sides survive.
    if part.margin.is_some() || part.padding.is_some() {
        w.section(&mut first, |w| {
            if let Some(margin) = &part.margin {
                w.scalar("margin", &fmt_margin_part(*margin));
            }
            if let Some(padding) = &part.padding {
                w.scalar("padding", &fmt_margin_part(*padding));
            }
        });
    }
    // What remains materializes over the null theme and diffs against
    // it: anything the part sets lands in the document.
    let merged = Theme::null().merge(part);
    emit_theme(&mut w, &merged, &Theme::null(), Some(part));
    w.out
}

/// Serialize the difference between `theme` and `base` as a sparse
/// overlay document opening with `extends: <extends>`. `extends`
/// names the base the way the loader resolves it — a built-in
/// variant name or a file path. Only fields differing from `base`
/// are emitted: a GUI editor whose user started from `bw` and moved
/// two sliders writes a two-slider file.
pub fn export_theme_diff(theme: &Theme, base: &Theme, extends: &str) -> String {
    let mut w = Emitter::new(Mode::Diff);
    w.scalar("api_version", super::API_VERSION);
    w.scalar("extends", &yaml_str(extends));
    emit_theme(&mut w, theme, base, None);
    w.out
}

/// [`export_theme_diff`] without the `extends`: the same sparse
/// difference between `theme` and `base`, emitted as a part document
/// that names no base. Loading the output through
/// [`load_theme_part`](super::load_theme_part) hands back a part that
/// merges over `base` to `theme` — the shape for a GUI editor whose
/// user wants the tweaks as a reusable overlay rather than a document
/// tied to where they started. Field clears against `base` spell
/// `null` / `none` and mean nothing over a base that doesn't set them,
/// exactly as in [`export_theme_diff`].
pub fn export_theme_part_diff(theme: &Theme, base: &Theme) -> String {
    let mut w = Emitter::new(Mode::Diff);
    w.scalar("api_version", super::API_VERSION);
    emit_theme(&mut w, theme, base, None);
    w.out
}

/// Insert a document's metadata keys (`name`, `description`,
/// `version`) into an exported theme document, directly after its
/// `api_version` header — the header position the loader reads
/// document metadata from. A theme carries no metadata, so the four
/// exporters emit none; this is how a GUI editor adds what the user
/// typed. Keys without a value are omitted; an all-empty `meta`
/// returns `yaml` unchanged.
pub fn with_meta(yaml: &str, meta: &super::ThemeYamlMeta) -> String {
    let mut w = Emitter::new(Mode::Full);
    if let Some(name) = &meta.name {
        w.scalar("name", &yaml_str(name));
    }
    if let Some(description) = &meta.description {
        w.scalar("description", &yaml_str(description));
    }
    if let Some(version) = &meta.version {
        w.scalar("version", &yaml_str(version));
    }
    if w.out.is_empty() {
        return yaml.to_string();
    }
    // `api_version` is always the first line of an export.
    match yaml.split_once('\n') {
        Some((head, rest)) => format!("{head}\n{}{rest}", w.out),
        None => format!("{yaml}\n{}", w.out),
    }
}

/// Whether a map that ends up with no entries is dropped or spelled
/// `{}` (an empty map is meaningful for a `Set` slot or an
/// all-defaults layer, noise for a diff section).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Empty {
    Omit,
    Emit,
}

/// Which shape an emission takes: every field spelled out, or only
/// the fields differing from the base the document merges over.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Spell every field out (a self-contained export).
    Full,
    /// Emit only what differs from the base (a diff or part export).
    Diff,
}

/// Whether a resettable field emits, and how: its value, a reset when
/// cleared against a base that sets it, or nothing.
enum Emit {
    Set,
    Reset,
    Skip,
}

/// The emission context: the YAML being written — indented lines
/// appended to a buffer, with a mark/rollback pair for maps whose
/// contents turn out empty — and the [`Mode`] in effect for the
/// subtree being emitted.
struct Emitter {
    out: String,
    indent: usize,
    mode: Mode,
}

impl Emitter {
    /// An empty document emitted in `mode`.
    fn new(mode: Mode) -> Self {
        Self {
            out: String::new(),
            indent: 0,
            mode,
        }
    }

    /// The buffer length, for [`Self::close_map`]'s rollback.
    fn mark(&self) -> usize {
        self.out.len()
    }

    /// One line at the current indentation.
    fn line(&mut self, text: &str) {
        for _ in 0..self.indent {
            self.out.push_str("  ");
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    /// A `key: value` line.
    fn scalar(&mut self, key: &str, value: &str) {
        self.line(&format!("{key}: {value}"));
    }

    /// Open a nested map under `key`; the returned marks go to
    /// [`Self::close_map`].
    fn open_map(&mut self, key: &str) -> (usize, usize) {
        let mark = self.mark();
        self.line(&format!("{key}:"));
        self.indent += 1;
        (mark, self.out.len())
    }

    /// Close a map opened by [`Self::open_map`]. Nothing emitted
    /// inside rolls the key back and either drops the key or spells
    /// `key: {}`.
    fn close_map(&mut self, key: &str, opened: (usize, usize), empty: Empty) {
        self.indent -= 1;
        if self.out.len() == opened.1 {
            self.out.truncate(opened.0);
            if matches!(empty, Empty::Emit) {
                self.scalar(key, "{}");
            }
        }
    }

    /// Run `f` as one top-level section, separating it from the
    /// previous section with a blank line when it emitted anything.
    fn section(&mut self, first: &mut bool, f: impl FnOnce(&mut Self)) {
        let mark = self.mark();
        f(self);
        if self.out.len() != mark {
            if !*first {
                self.out.insert(mark, '\n');
            }
            *first = false;
        }
    }

    /// Whether the current scope spells every field out.
    fn full(&self) -> bool {
        self.mode == Mode::Full
    }

    /// Run `f` in full mode when `full`, in diff mode otherwise,
    /// restoring the current mode afterwards — for a subtree whose
    /// base is not the one the document merges over (an empty
    /// default, say), where every set field must spell out.
    fn with_full(&mut self, full: bool, f: impl FnOnce(&mut Self)) {
        let saved = self.mode;
        self.mode = if full { Mode::Full } else { Mode::Diff };
        f(self);
        self.mode = saved;
    }

    /// Whether a value emits against its base's: always in full mode,
    /// when it differs in diff mode.
    fn differs<T: PartialEq + ?Sized>(&self, curr: &T, base: &T) -> bool {
        self.full() || curr != base
    }

    /// Should `curr` appear in the output? A field emits when it is
    /// set and [`differs`](Self::differs) from the base's. Rich-text
    /// style deltas use this bool form: their fields have no reset
    /// spelling (an inexpressible diff falls back to `base: empty`
    /// upstream, see `emit_rich_text`).
    fn field<T: PartialEq>(&self, curr: &Option<T>, base: &Option<T>) -> bool {
        curr.is_some() && self.differs(curr, base)
    }

    /// The tri-state [`field`](Self::field) plus the reset case: `None`
    /// where the base holds a `Some` spells a reset, in either mode.
    fn emit_field<T: PartialEq>(&self, curr: &Option<T>, base: &Option<T>) -> Emit {
        match (curr, base) {
            (Some(_), _) if self.differs(curr, base) => Emit::Set,
            (None, Some(_)) => Emit::Reset,
            _ => Emit::Skip,
        }
    }

    /// A resettable field: its value when set (a diff emits it only
    /// when it differs from the base's), `null` when cleared against
    /// a base that sets it.
    fn opt_field<T: PartialEq>(
        &mut self,
        key: &str,
        curr: &Option<T>,
        base: &Option<T>,
        fmt: impl FnOnce(&T) -> String,
    ) {
        match self.emit_field(curr, base) {
            Emit::Set => self.scalar(key, &fmt(curr.as_ref().unwrap())),
            Emit::Reset => self.scalar(key, "null"),
            Emit::Skip => {}
        }
    }

    /// A resettable color field — `none`, the explicit no-color, is
    /// the color spelling of a reset.
    fn color_field(&mut self, key: &str, curr: &Option<ThemeColor>, base: &Option<ThemeColor>) {
        match self.emit_field(curr, base) {
            Emit::Set => self.scalar(key, &color_str(curr.as_ref().unwrap())),
            Emit::Reset => self.scalar(key, "none"),
            Emit::Skip => {}
        }
    }

    /// A concrete margin field: the shortest shorthand in full mode;
    /// in diff mode only the sides differing from the base's, unset
    /// sides spelled `inherit` (nothing at all when no side differs).
    fn margin(&mut self, key: &str, curr: Margin, base: Margin) {
        if self.full() {
            self.scalar(key, &fmt_margin(curr));
        } else if let Some(diff) =
            margin_part_diff(self, &MarginPart::from(curr), &MarginPart::from(base))
        {
            self.scalar(key, &fmt_margin_part(diff));
        }
    }

    /// A resettable sparse margin field: the sides set and differing
    /// from the base's (every set side when the base sets none), `null`
    /// when cleared against a base that sets it.
    fn opt_margin_field(
        &mut self,
        key: &str,
        curr: &Option<MarginPart>,
        base: &Option<MarginPart>,
    ) {
        match self.emit_field(curr, base) {
            Emit::Set => {
                let part = curr.as_ref().unwrap();
                let empty = MarginPart::default();
                let base_part = base.as_ref().unwrap_or(&empty);
                if let Some(diff) = margin_part_diff(self, part, base_part) {
                    self.scalar(key, &fmt_margin_part(diff));
                }
            }
            Emit::Reset => self.scalar(key, "null"),
            Emit::Skip => {}
        }
    }
}

/// The sides of `curr` differing from `base`'s, as a `MarginPart` —
/// `None` when nothing differs. Every set side counts in full mode.
fn margin_part_diff(w: &Emitter, curr: &MarginPart, base: &MarginPart) -> Option<MarginPart> {
    let side = |c: Option<Length>, b: Option<Length>| match c {
        Some(v) if w.differs(&Some(v), &b) => Some(v),
        _ => None,
    };
    let part = MarginPart {
        top: side(curr.top, base.top),
        right: side(curr.right, base.right),
        bottom: side(curr.bottom, base.bottom),
        left: side(curr.left, base.left),
    };
    (!part.is_empty()).then_some(part)
}

/// The whole theme. `base` is the theme the loader merges the
/// document over (`Theme::default()` for a full export). `part` is
/// the part a part export materialized `theme` from: the palette and
/// root margin / padding sections are then emitted from the part
/// itself (by the caller), where explicit removals and zeroed sides
/// survive, and the rich-text section keeps the part's own base
/// choice, for the same reason.
fn emit_theme(w: &mut Emitter, theme: &Theme, base: &Theme, part: Option<&ThemePart>) {
    let with_palette = part.is_none();
    let with_root_margins = part.is_none();
    let rich_part = part.and_then(|p| p.rich_text.as_ref());
    // A diff's `extends` line is already out, so its first section
    // separates from it; a full export starts at the top of the file.
    let mut first = w.full();
    if with_palette {
        w.section(&mut first, |w| {
            emit_palette(w, &theme.palette, &base.palette)
        });
    }
    w.section(&mut first, |w| {
        if w.differs(&theme.scales, &base.scales) {
            let opened = w.open_map("scales");
            scales::emit_scales(w, &theme.scales, &base.scales);
            w.close_map("scales", opened, Empty::Omit);
        }
    });
    w.section(&mut first, |w| {
        if w.differs(&theme.text, &base.text) {
            let opened = w.open_map("text");
            emit_text_element(w, &theme.text, &base.text);
            w.close_map("text", opened, Empty::Emit);
        }
        if w.differs(&theme.line, &base.line) {
            let opened = w.open_map("line");
            emit_line_element(w, &theme.line, &base.line);
            w.close_map("line", opened, Empty::Emit);
        }
        if w.differs(&theme.rect, &base.rect) {
            let opened = w.open_map("rect");
            emit_rect_element(w, &theme.rect, &base.rect);
            w.close_map("rect", opened, Empty::Emit);
        }
    });
    w.section(&mut first, |w| {
        emit_slot(w, "title", &theme.title, &base.title, emit_text_element);
        emit_slot(
            w,
            "subtitle",
            &theme.subtitle,
            &base.subtitle,
            emit_text_element,
        );
        emit_slot(
            w,
            "caption",
            &theme.caption,
            &base.caption,
            emit_text_element,
        );
        if w.differs(&theme.text_align_to, &base.text_align_to) {
            w.scalar(
                "text_align_to",
                words::word(words::ALIGN_TO_WORDS, &theme.text_align_to),
            );
        }
        emit_slot(
            w,
            "background",
            &theme.background,
            &base.background,
            emit_rect_element,
        );
        // A part export emits the root margins from the part itself.
        if w.full() || with_root_margins {
            w.margin("margin", theme.margin, base.margin);
            w.margin("padding", theme.padding, base.padding);
        }
        let locale_differs = if w.full() {
            theme.locale != zygos::Locale::default()
        } else {
            theme.locale != base.locale
        };
        if locale_differs {
            w.scalar("locale", &yaml_str(theme.locale.tag()));
        }
    });
    w.section(&mut first, |w| match rich_part {
        Some(part) => emit_rich_text_part(w, part),
        None => emit_rich_text(w, theme, base),
    });
    w.section(&mut first, |w| {
        if w.differs(&theme.plot, &base.plot) {
            let opened = w.open_map("plot");
            plot::emit_plot(w, &theme.plot, &base.plot);
            w.close_map("plot", opened, Empty::Omit);
        }
    });
    w.section(&mut first, |w| {
        table::emit_table(w, &theme.table, &base.table)
    });
}
