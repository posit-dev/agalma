//! Theming system — configurable visuals for every chrome surface and
//! geom default in a plot layer.
//!
//! - The top-level [`Theme`] bundles a semantic [`Palette`], root
//!   text / line / rect elements, chrome slots, per-geom defaults and
//!   a [`Locale`] tag; [`ThemePart`] is its sparse override mirror.
//! - Element colors are [`ThemeColor`] references into the theme's
//!   [`Palette`] (`paper` / `ink` / `accent`). Swap `paper` ↔ `ink`
//!   with `Theme::invert()` to flip a light theme into a dark theme.
//! - Numeric measurements are [`Length`] — either absolute pt or
//!   `Rel(n)` against the inherited parent (ggplot2's `rel()`).
//! - Three reusable element types — [`TextElement`], [`LineElement`],
//!   [`RectElement`]. Every chrome slot is an [`Element<T>`] =
//!   `Inherit | Blank | Set`.
//! - Axis-like chrome (plot axes + legends' tick component) shares
//!   one [`AxisTheme`] struct, with a three-layer cascade for plot
//!   axes ([`PerAxis`]).
//! - Legends factor into a [`LegendTheme`] with [`KeyTheme`] /
//!   [`BarTheme`] sub-structs for symmetry.

pub mod axis;
pub mod builtin;
pub mod cascade;
pub mod element;
pub mod font;
pub mod geom;
pub mod legend;
pub mod plot;
pub mod root;
pub mod scales;
pub mod table;
/// The color walk every named-color validator needs: visits every
/// [`ThemeColor`]-bearing slot in a theme. Public so a theme *format*
/// in a consuming crate can validate named-color references post-merge.
pub mod walk;

#[cfg(test)]
mod tests;

pub use crate::font::{
    FontFamilyEntry, FontFeature, FontStyle, FontVariation, FontWeight, FontWidth,
    GenericFamilyKind,
};
pub use crate::length::{
    pt, rel, Length, LengthAnchor, LengthAnchors, Margin, MarginPart, DEFAULT_LINEWIDTH_PT,
    DEFAULT_TEXT_LINEHEIGHT, DEFAULT_TEXT_SIZE_PT,
};
pub use crate::palette::{Palette, PalettePart, ThemeColor};
pub use crate::rich::{RichTextSheetBase, RichTextSheetPart};
pub use crate::style::{HAlign, VAlign};
pub use axis::{
    axis_concrete_defaults, AxisTheme, AxisThemePart, PerAxis, PerAxisPart, ResolvedAxis,
    TitleLocation, DEFAULT_AXIS_TITLE_SIZE_PT, DEFAULT_MINOR_TICK_LENGTH_PT, DEFAULT_TICK_GAP_PT,
    DEFAULT_TICK_LENGTH_PT, DEFAULT_TITLE_GAP_PT,
};
pub use cascade::{Alternating, PerChannel, Sided};
pub use element::{
    line_concrete_defaults, rect_concrete_defaults, text_concrete_defaults, AlignTo, Element,
    LineElement, LineElementClear, LineElementPart, LineStyle, RectElement, RectElementClear,
    RectElementPart, Rotation, Substrokes, TextElement, TextElementClear, TextElementPart,
};
pub use font::FontSpec;
pub use geom::{
    GeomTheme, GeomThemePart, ImageDefaults, ImageDefaultsPart, ImageFit, LineDefaults,
    LineDefaultsPart, PointDefaults, PointDefaultsPart, ShapeDefaults, ShapeDefaultsPart,
    TextDefaults, TextDefaultsPart, TextFitDefaults, TextFitDefaultsPart, TextPathDefaults,
    TextPathDefaultsPart, DEFAULT_GEOM_ANCHOR, DEFAULT_GEOM_FONT_WEIGHT, DEFAULT_IMAGE_OPACITY,
    DEFAULT_MARKER_OUTLINE_PT, DEFAULT_MAX_FONT_PT, DEFAULT_MIN_FONT_PT, DEFAULT_POINT_SHAPE,
    DEFAULT_POINT_SIZE_PT, DEFAULT_TEXT_GEOM_SIZE_PT, DEFAULT_TEXT_PATH_ANCHOR_X,
};
pub use legend::{
    BarTheme, BarThemePart, Direction, KeyTheme, KeyThemePart, LegendTheme, LegendThemePart,
    DEFAULT_BAR_LENGTH, DEFAULT_BAR_WIDTH, DEFAULT_KEY_SIZE,
};
pub use plot::{PlotTheme, PlotThemePart, DEFAULT_LEGEND_GAP_PT, DEFAULT_LEGEND_SPACING_PT};
pub use root::{Theme, ThemePart};
pub use scales::{
    AlphaScaleDefaults, AlphaScaleDefaultsPart, ColorScaleDefaults, ColorScaleDefaultsPart,
    LinetypeScaleDefaults, LinetypeScaleDefaultsPart, LinewidthScaleDefaults,
    LinewidthScaleDefaultsPart, ScaleDefaults, ScaleDefaultsPart, ShapeScaleDefaults,
    ShapeScaleDefaultsPart, SizeScaleDefaults, SizeScaleDefaultsPart,
};
pub use table::{
    FrameSide, InteriorOrientation, RegionRules, RegionRulesPart, ResolvedRule, ResolvedTableCells,
    RulePosition, RuleRegion, TableCellKind, TableCellTheme, TableCellThemePart, TableHeading,
    TableHeadingPart, TableRules, TableRulesPart, TableTheme, TableThemePart,
};
pub use zygos::Locale;
