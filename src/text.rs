//! Shaper-facing text style — the concrete, fully-resolved description
//! of a run of text, as plain data. The shaper in the consuming crate
//! plumbs these fields through to whatever shaping engine it uses;
//! nothing here names one. [`FontRequest`] is the matching record of
//! the face a shaped run asked for, for backends that name fonts.

use crate::font::{FontFamilyEntry, FontFeature, FontStyle, FontVariation, GenericFamilyKind};

/// Line-height specification: either a font-size multiplier (the CSS
/// `line-height: 1.2` style) or an absolute pt value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// Multiplier of the run's own font size. `Mult(1.2)` = 120% of
    /// `size_pt`.
    Mult(f32),
    /// Absolute line height in points (DPI-independent).
    Absolute(f32),
}

impl Default for LineHeight {
    /// `Mult(1.2)` — matches the CSS / typesetting default.
    fn default() -> Self {
        LineHeight::Mult(1.2)
    }
}

/// Shaper-facing text style. Carries every axis the shaper plumbs
/// through to the shaper — size, family chain, weight, width (CSS
/// `font-width` ratio), style (italic / oblique), OpenType feature
/// toggles, and variable-font variations.
///
/// Sizes are in **points** (1pt = 1/72 inch) — DPI-independent. The
/// conversion to pixels happens at shaping time using the DPI
/// passed there.
///
/// Additional axes (letter spacing, decorations, …) are added as
/// chrome paths and geoms call for them.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size in points (1pt = 1/72 inch).
    pub size_pt: f32,
    /// Ordered fallback chain of font families. Empty falls back to a
    /// generic sans-serif at shape time.
    pub families: Vec<FontFamilyEntry>,
    /// CSS-style font weight (400 = normal, 700 = bold).
    pub weight: u16,
    /// CSS `font-width` ratio — 1.0 = normal, 0.5 = ultra-condensed,
    /// 2.0 = ultra-expanded.
    pub width: f32,
    /// Style axis — upright, italic, or oblique with a slant angle.
    pub style: FontStyle,
    /// Line height — relative-to-size multiplier or absolute pt.
    pub line_height: LineHeight,
    /// Letter spacing (tracking) in 1/1000 em — extra horizontal
    /// advance inserted between every pair of glyphs, as a fraction of
    /// the font size, so `20.0` is `0.02 em` and reads the same at
    /// every size. `0.0` is the natural font advance; positive values
    /// loosen, negative values tighten. The same unit
    /// [`crate::rich::StyleDelta`] uses, so a value crosses between
    /// plain and rich text unchanged.
    pub tracking: f32,
    /// Underline the text. Drawn at the font's reported underline
    /// position and thickness; the brush passed to `draw_text` (in the consuming renderer) is
    /// reused for the decoration line.
    pub underline: bool,
    /// Strike through the text. Drawn at the font's reported
    /// strikethrough position and thickness; brush reused as above.
    pub strikethrough: bool,
    /// OpenType feature toggles applied to the whole run.
    pub features: Vec<FontFeature>,
    /// Variable-font axis values applied to the whole run.
    pub variations: Vec<FontVariation>,
}

impl TextStyle {
    /// Construct a style with the given point size, empty family chain
    /// (defaults to sans-serif at shape time), weight `400`, normal
    /// width and style, no letter spacing, no features, no variations.
    pub fn new(size_pt: f32) -> Self {
        Self {
            size_pt,
            families: Vec::new(),
            weight: 400,
            width: 1.0,
            style: FontStyle::Normal,
            line_height: LineHeight::default(),
            tracking: 0.0,
            underline: false,
            strikethrough: false,
            features: Vec::new(),
            variations: Vec::new(),
        }
    }

    /// Set the preferred font family to a single named face. Replaces
    /// any previously-set chain.
    pub fn family(mut self, name: impl Into<String>) -> Self {
        self.families = vec![FontFamilyEntry::Named(name.into())];
        self
    }

    /// Replace the family fallback chain with the given iterator.
    pub fn families(mut self, entries: impl IntoIterator<Item = FontFamilyEntry>) -> Self {
        self.families = entries.into_iter().collect();
        self
    }

    /// Append a generic family category to the fallback chain.
    pub fn generic_family(mut self, kind: GenericFamilyKind) -> Self {
        self.families.push(FontFamilyEntry::Generic(kind));
        self
    }

    /// Set the CSS-style font weight (400 = normal, 700 = bold).
    pub fn weight(mut self, w: u16) -> Self {
        self.weight = w;
        self
    }

    /// Set the CSS `font-width` ratio (1.0 = normal).
    pub fn width(mut self, ratio: f32) -> Self {
        self.width = ratio;
        self
    }

    /// Convenience — toggle the `Italic` style. `true` sets the style
    /// to `Italic`; `false` sets it back to `Normal`.
    pub fn italic(mut self, yes: bool) -> Self {
        self.style = if yes {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        self
    }

    /// Set the style axis directly (Normal / Italic / Oblique).
    pub fn style(mut self, style: FontStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the line height.
    pub fn line_height(mut self, lh: LineHeight) -> Self {
        self.line_height = lh;
        self
    }

    /// Set the letter spacing (tracking) in 1/1000 em — `20.0` is
    /// `0.02 em`. Positive values loosen the glyph advance, negative
    /// values tighten it; `0.0` is the natural advance. Relative to the
    /// font size, so it survives a change of size.
    pub fn tracking(mut self, per_mille_em: f32) -> Self {
        self.tracking = per_mille_em;
        self
    }

    /// Toggle the underline decoration. The line is drawn at the
    /// font's reported underline position and thickness, in the same
    /// brush as the text.
    pub fn underline(mut self, yes: bool) -> Self {
        self.underline = yes;
        self
    }

    /// Toggle the strikethrough decoration. The line is drawn at the
    /// font's reported strikethrough position and thickness, in the
    /// same brush as the text.
    pub fn strikethrough(mut self, yes: bool) -> Self {
        self.strikethrough = yes;
        self
    }

    /// Replace the OpenType feature settings.
    pub fn features(mut self, items: impl IntoIterator<Item = FontFeature>) -> Self {
        self.features = items.into_iter().collect();
        self
    }

    /// Replace the variable-font axis assignments.
    pub fn variations(mut self, items: impl IntoIterator<Item = FontVariation>) -> Self {
        self.variations = items.into_iter().collect();
        self
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(14.0)
    }
}

/// How a face was *asked* for, as a CSS-shaped description.
///
/// A backend that emits text as text — SVG, and a future PDF — needs to
/// name the font it is referencing, and the name exists only in the
/// request: the resolved face carries its family in its own `name`
/// table, which the shaper does not surface. So this travels beside the
/// resolved face rather than being derived from it, and it means the
/// same thing CSS `font-family` means.
#[derive(Clone, Debug, PartialEq)]
pub struct FontRequest {
    /// Fallback chain, most preferred first. Mirrors CSS `font-family`.
    pub families: Vec<FontFamilyEntry>,
    /// CSS numeric weight (400 normal, 700 bold).
    pub weight: u16,
    /// Upright, italic, or oblique.
    pub style: FontStyle,
    /// CSS `font-width` ratio — 1.0 is normal.
    pub width: f32,
    /// Letter spacing in 1/1000 em. Already folded into the shaped
    /// advances; carried so a backend can restate it.
    pub tracking: f32,
    /// Size in points, before the DPI conversion the shaped run carries.
    pub size_pt: f32,
    /// OpenType feature toggles applied to the run.
    pub features: Vec<FontFeature>,
    /// Variable-font axis values applied to the run.
    pub variations: Vec<FontVariation>,
}
