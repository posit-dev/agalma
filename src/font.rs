//! Font-description vocabulary — the family, weight, width, style,
//! OpenType-feature and variable-font-axis types shared by the text
//! layer ([`crate::text::TextStyle`] / [`crate::text::FontRequest`]) and
//! the theme's sparse [`crate::theme::FontSpec`].
//!
//! Plain data with no shaping behind it: a host shaper maps these onto
//! whatever font engine it drives.

/// Generic font-family categories mirroring the CSS surface. The host
/// shaper resolves each to a concrete face — independent of any specific
/// named family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GenericFamilyKind {
    /// Serifed faces — Times-like.
    Serif,
    /// Sans-serif faces — Helvetica-like.
    SansSerif,
    /// Monospaced faces.
    Mono,
    /// Cursive / script faces.
    Cursive,
    /// Decorative / fantasy faces.
    Fantasy,
    /// Operating-system UI font.
    SystemUi,
}

/// One entry in a font-family fallback chain. Named entries reference a
/// specific face by string; generic entries pick a CSS-style category.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FontFamilyEntry {
    /// A specific named family (e.g. `"Helvetica"`).
    Named(String),
    /// A generic family category.
    Generic(GenericFamilyKind),
}

/// CSS / OpenType weight axis: integer 1..=1000 (in practice 100..=900).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FontWeight(pub u16);

impl FontWeight {
    /// Numeric weight 100 — "Thin" / "Hairline".
    pub const THIN: Self = Self(100);
    /// Numeric weight 200 — "Extra Light" / "Ultra Light".
    pub const EXTRA_LIGHT: Self = Self(200);
    /// Numeric weight 300 — "Light".
    pub const LIGHT: Self = Self(300);
    /// Numeric weight 400 — "Regular" / "Normal".
    pub const REGULAR: Self = Self(400);
    /// Numeric weight 500 — "Medium".
    pub const MEDIUM: Self = Self(500);
    /// Numeric weight 600 — "Semi Bold" / "Demi Bold".
    pub const SEMIBOLD: Self = Self(600);
    /// Numeric weight 700 — "Bold".
    pub const BOLD: Self = Self(700);
    /// Numeric weight 800 — "Extra Bold" / "Ultra Bold".
    pub const EXTRA_BOLD: Self = Self(800);
    /// Numeric weight 900 — "Black" / "Heavy".
    pub const BLACK: Self = Self(900);
}

impl Default for FontWeight {
    /// `REGULAR` (400).
    fn default() -> Self {
        Self::REGULAR
    }
}

/// Font width axis — semantic constants from condensed to expanded.
/// The named variants map onto the canonical CSS `font-stretch`
/// percentages (50% → UltraCondensed, … 200% → UltraExpanded).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FontWidth {
    /// 50% of normal width.
    UltraCondensed,
    /// 62.5%.
    ExtraCondensed,
    /// 75%.
    Condensed,
    /// 87.5%.
    SemiCondensed,
    /// 100% — the default.
    #[default]
    Normal,
    /// 112.5%.
    SemiExpanded,
    /// 125%.
    Expanded,
    /// 150%.
    ExtraExpanded,
    /// 200%.
    UltraExpanded,
}

/// Font style axis — upright, italic, or oblique with a slant angle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FontStyle {
    /// Upright glyphs (the default).
    #[default]
    Normal,
    /// Italic — a separate set of glyphs designed for slanted use.
    Italic,
    /// Oblique — upright glyphs slanted by the given angle in degrees.
    /// Typical range 8°–20°.
    Oblique(f32),
}

/// OpenType feature toggle. `tag` is the 4-char feature tag (e.g.
/// `*b"liga"`); `value` is the feature parameter (0 = off, 1 = on for
/// most binary features; specific indices for stylistic-set
/// features like `ss01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FontFeature {
    /// OpenType 4-byte tag.
    pub tag: [u8; 4],
    /// Feature value.
    pub value: u32,
}

impl FontFeature {
    /// Construct a feature toggle from a 4-byte tag and value.
    #[inline]
    pub const fn new(tag: [u8; 4], value: u32) -> Self {
        Self { tag, value }
    }
}

/// Variable-font variation axis assignment. `tag` is the 4-char axis
/// tag (e.g. `*b"wght"`); `value` is the axis position (units are
/// axis-specific — `wght` is the weight numeric, `opsz` is optical
/// size in pt, etc.).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FontVariation {
    /// Variable-font 4-byte axis tag.
    pub tag: [u8; 4],
    /// Axis position.
    pub value: f32,
}

impl FontVariation {
    /// Construct a variation from a 4-byte tag and value.
    #[inline]
    pub const fn new(tag: [u8; 4], value: f32) -> Self {
        Self { tag, value }
    }
}
