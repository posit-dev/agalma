//! Small styling enums and helpers shared by the theme tree and a text
//! layer: [`HAlign`] / [`VAlign`] (alignment within a slot) and the
//! named linetype constructors over [`LinetypeStep`].
//!
//! Measurements live in [`crate::length`] and palette colors in
//! [`crate::palette`].

// `LinetypeStep` lives in `zygos` so a scale can carry a column of dash
// patterns; re-exported here beside the named linetype constructors.
// Step lengths are multiples of the stroked line's width — the
// dash/marker–gap alternation it describes is enforced by the
// consuming renderer's linetype constructors.
pub use zygos::LinetypeStep;

// ─── Alignment ──────────────────────────────────────────────────────────────

/// Horizontal alignment — for text justification within a slot, and
/// for `hjust`-style anchor positioning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum HAlign {
    /// Align with the start edge (left in left-to-right scripts).
    #[default]
    Start,
    /// Centre within the slot.
    Center,
    /// Align with the end edge (right in left-to-right scripts).
    End,
    /// Stretch lines to fill the slot width.
    Justify,
}

/// Vertical alignment — for text baseline positioning within a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum VAlign {
    /// Align with the top edge of the slot.
    Top,
    /// Centre vertically within the slot.
    #[default]
    Middle,
    /// Align with the alphabetic baseline within the slot.
    Baseline,
    /// Align with the bottom edge of the slot.
    Bottom,
}

// ─── Named linetype constructors ─────────────────────────────────────────────

/// `[]` — a solid line: no dashes, no gaps. The empty pattern walks as
/// one continuous stroke.
pub fn solid() -> std::sync::Arc<[LinetypeStep]> {
    std::sync::Arc::from(Vec::<LinetypeStep>::new())
}

/// `[Dash(6), Gap(4)]` — the shared table from
/// `zygos::patterns::linetype`.
pub fn dashed() -> std::sync::Arc<[LinetypeStep]> {
    std::sync::Arc::from(zygos::patterns::linetype::DASHED)
}

/// `[Dash(1), Gap(2)]` — the shared table from
/// `zygos::patterns::linetype`.
pub fn dotted() -> std::sync::Arc<[LinetypeStep]> {
    std::sync::Arc::from(zygos::patterns::linetype::DOTTED)
}

/// `[Dash(1), Gap(2), Dash(6), Gap(2)]` — the shared table from
/// `zygos::patterns::linetype`.
pub fn dashdot() -> std::sync::Arc<[LinetypeStep]> {
    std::sync::Arc::from(zygos::patterns::linetype::DOTDASH)
}
