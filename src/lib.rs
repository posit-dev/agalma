//! Theming for data visualization: the styling vocabulary themes are
//! expressed in, and the theme tree itself — chrome elements, palettes,
//! cascades, built-in variants — as plain data types with no rendering
//! behind them.
//!
//! - [`font`] — the font-description vocabulary: family chains,
//!   weight / width / style axes, OpenType features and variable-font
//!   variations.
//! - [`length`] — measurements: [`Length`] / [`Margin`] /
//!   [`MarginPart`], the [`LengthAnchors`] root context, and the
//!   `DEFAULT_*` bottom-of-cascade constants.
//! - [`palette`] — [`Palette`] / [`PalettePart`] semantic color
//!   anchors and [`ThemeColor`] references into them.
//! - [`style`] — alignment enums, image sampling mode, and the named
//!   linetype constructors.
//! - [`text`] — the shaper-facing [`TextStyle`](text::TextStyle): a
//!   concrete, resolved description of a text run, and
//!   [`FontRequest`](text::FontRequest), the face a run asked for.
//! - [`rich`] — rich-text style sheets and deltas: the styling half of
//!   a markdown-flavoured text layer.
//! - [`theme`] — the theme tree: elements, cascades, sub-themes for
//!   plots and tables, built-in variants, and the color walk a theme
//!   format validates named references against.
//! - [`yaml`] (`yaml` feature) — the hand-authorable YAML theme
//!   loader and exporter.
//!
//! The crate root re-exports the core vocabulary — [`Length`],
//! [`Margin`], [`MarginPart`], [`LengthAnchor`], [`LengthAnchors`],
//! [`pt`], [`rel`], [`Palette`], [`PalettePart`], [`ThemeColor`],
//! [`HAlign`], [`VAlign`]; everything else is namespaced by module.

#[cfg(feature = "brand")]
pub mod brand;
pub mod css;
pub mod filter;
pub mod font;
pub mod length;
pub mod palette;
pub mod rich;
pub mod style;
pub mod text;
pub mod theme;
#[cfg(feature = "yaml")]
pub mod yaml;

// The crate root carries the core vocabulary — measurements, palette
// colors and alignment. Everything else is namespaced by module.
pub use length::{pt, rel, Length, LengthAnchor, LengthAnchors, Margin, MarginPart};
pub use palette::{Palette, PalettePart, ThemeColor};
pub use style::{HAlign, VAlign};
