//! Shaper-facing text style — the concrete, fully-resolved description
//! of a run of text, as plain data. The shaper in the consuming crate
//! plumbs these fields through to whatever shaping engine it uses;
//! nothing here names one.

use crate::style::{
    FontFamilyEntry, FontFeatureSetting, FontStyleKind, FontVariationSetting, GenericFamilyKind,
};

/// Line-height specification. Mirrors parley's `LineHeight` minus the
/// metrics-relative variant — chrome callers either want a font-size
/// multiplier (the CSS `line-height: 1.2` style) or an absolute pt
/// value, never the metrics-relative form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// Multiplier of the font size. `Relative(1.2)` = 120% of `size_pt`.
    Relative(f32),
    /// Absolute line height in points (DPI-independent).
    Absolute(f32),
}

impl Default for LineHeight {
    /// `Relative(1.2)` — matches the CSS / typesetting default.
    fn default() -> Self {
        LineHeight::Relative(1.2)
    }
}

/// Shaper-facing text style. Carries every axis the shaper plumbs
/// through to parley — size, family chain, weight, width (CSS
/// `font-width` ratio), style (italic / oblique), OpenType feature
/// toggles, and variable-font variations.
///
/// Sizes are in **points** (1pt = 1/72 inch) — DPI-independent. The
/// conversion to pixels happens inside [`TextRun::new`] using the DPI
/// passed at shaping time.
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
    pub style: FontStyleKind,
    /// Line height — relative-to-size multiplier or absolute pt.
    pub line_height: LineHeight,
    /// Letter spacing (tracking) in 1/1000 em — extra horizontal
    /// advance inserted between every pair of glyphs, as a fraction of
    /// the font size, so `20.0` is `0.02 em` and reads the same at
    /// every size. `0.0` is the natural font advance; positive values
    /// loosen, negative values tighten. Marquee's unit, and the one
    /// [`crate::rich::StyleDelta`] uses, so a
    /// value crosses between the two shapers unchanged.
    pub tracking: f32,
    /// Underline the text. Drawn at the font's reported underline
    /// position and thickness; the brush passed to `draw_text` (in the consuming renderer) is
    /// reused for the decoration line.
    pub underline: bool,
    /// Strike through the text. Drawn at the font's reported
    /// strikethrough position and thickness; brush reused as above.
    pub strikethrough: bool,
    /// OpenType feature toggles applied to the whole run.
    pub features: Vec<FontFeatureSetting>,
    /// Variable-font axis values applied to the whole run.
    pub variations: Vec<FontVariationSetting>,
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
            style: FontStyleKind::Normal,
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
            FontStyleKind::Italic
        } else {
            FontStyleKind::Normal
        };
        self
    }

    /// Set the style axis directly (Normal / Italic / Oblique).
    pub fn style(mut self, kind: FontStyleKind) -> Self {
        self.style = kind;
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
    pub fn features(mut self, items: impl IntoIterator<Item = FontFeatureSetting>) -> Self {
        self.features = items.into_iter().collect();
        self
    }

    /// Replace the variable-font axis assignments.
    pub fn variations(mut self, items: impl IntoIterator<Item = FontVariationSetting>) -> Self {
        self.variations = items.into_iter().collect();
        self
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(14.0)
    }
}
