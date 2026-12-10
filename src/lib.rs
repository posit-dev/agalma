//! Theming for data visualization: the styling vocabulary themes are
//! expressed in, and the theme tree itself — chrome elements, palettes,
//! cascades, built-in variants — as plain data types with no rendering
//! behind them.
//!
//! - [`style`] — the shared vocabulary: [`Length`](style::Length) /
//!   [`Margin`](style::Margin) measurements, [`Palette`](style::Palette)
//!   / [`ThemeColor`](style::ThemeColor), alignment enums,
//!   font-description types.
//! - [`text`] — the shaper-facing [`TextStyle`](text::TextStyle): a
//!   concrete, resolved description of a text run.
//! - [`rich`] — rich-text style sheets and deltas: the styling half of
//!   a markdown-flavoured text layer.
//! - [`theme`] — the theme tree: elements, cascades, sub-themes for
//!   plots and tables, built-in variants, and the color walk a theme
//!   format validates named references against.
//! - [`yaml`] (`yaml` feature) — the hand-authorable YAML theme
//!   loader and exporter.

pub mod rich;
pub mod style;
pub mod text;
pub mod theme;
#[cfg(feature = "yaml")]
pub mod yaml;

pub use style::*;
