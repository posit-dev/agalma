//! [`GeomTheme`] and its per-archetype default sub-structs.
//!
//! The theme owns defaults for four mark archetypes — `point`,
//! `line`, `polygon` and `text` — not for the consumer's geom
//! inventory. A consumer maps each of its drawing primitives onto one
//! archetype and reads defaults from `theme.plot.geom.<archetype>.<field>`
//! at draw time when no channel binding supplies the value: a
//! stroke-only curve reads `line` whether it is a segment, a polyline
//! or a spline, and a filled shape reads `polygon` whether it is a
//! rect, an ellipse or a ribbon. Defaults a consumer wants per
//! primitive beyond that granularity are the consumer's own
//! configuration, not theme vocabulary.
//!
//! The defaults are intentionally minimal: only style-related values
//! that a theme might reasonably override. Geometric / semantic
//! defaults (rect band offsets, B-spline degree, partial-wedge
//! sweep) stay as constants in each geom — they describe meaning,
//! not appearance.
//!
//! Colour fields are `Option<ThemeColor>`. `None` gives the
//! "channel-or-nothing" semantic (no channel bound and no theme
//! default = nothing rendered for that aesthetic). `Some(...)` sets
//! a default rendered colour the geom uses when the channel is
//! unbound. Built-in themes populate them with palette-anchored
//! values (ink for fills and strokes), so a geom draws from its
//! positional channels alone; `None` remains available to themes
//! that want an aesthetic to require a channel.
//!
//! Numeric fields are `Option` too: `None` falls back to the
//! documented format constants below (`DEFAULT_POINT_SIZE_PT` and
//! friends) at draw time — the geom counterpart of the element
//! types' `*_concrete_defaults()` safety net. [`GeomTheme::null`]
//! leaves every field unset; the built-in variants' [`Default`]
//! impls populate them.

use std::sync::Arc;

use kurbo::{Cap, Join};

use super::font::FontSpec;
use crate::font::FontWeight;
use crate::length::DEFAULT_LINEWIDTH_PT;
use crate::palette::ThemeColor;

/// Draw-time fallback for [`PointDefaults::size_pt`].
pub const DEFAULT_POINT_SIZE_PT: f64 = 5.0;
/// Draw-time fallback for [`PointDefaults::shape`].
pub const DEFAULT_POINT_SHAPE: &str = "circle";
/// Draw-time fallback for [`PointDefaults::marker_outline_pt`].
pub const DEFAULT_MARKER_OUTLINE_PT: f64 = 0.5;
/// Draw-time fallback for [`TextDefaults::size_pt`].
pub const DEFAULT_TEXT_GEOM_SIZE_PT: f64 = 12.0;
/// Draw-time fallback for the `weight` fields: regular weight, as a
/// raw CSS weight to match the geom weight channels.
pub const DEFAULT_GEOM_FONT_WEIGHT: u16 = FontWeight::REGULAR.0;
/// Draw-time fallback for the `anchor_x` / `anchor_y` fields (0 =
/// left / top, 0.5 = center, 1 = right / bottom).
pub const DEFAULT_GEOM_ANCHOR: f64 = 0.5;

/// Per-archetype default style values. Read at draw time when a
/// channel binding doesn't supply the value. The [`Default`] impl
/// carries the built-in archetype values; [`GeomTheme::null`] is the
/// unset counterpart a `complete: true` YAML theme merges over.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GeomTheme {
    /// Defaults for point marks (fill + optional outline).
    pub point: PointDefaults,
    /// Defaults for stroke-only marks (lines, segments, curves).
    pub line: LineDefaults,
    /// Defaults for filled-shape marks (fill + stroke).
    pub polygon: ShapeDefaults,
    /// Defaults for text marks.
    pub text: TextDefaults,
}

impl GeomTheme {
    /// The null geom defaults: no colors (every aesthetic requires a
    /// channel) and every numeric field unset, so draw time falls
    /// back to the format constants. The geom half of the base a
    /// `complete: true` YAML theme merges over.
    pub fn null() -> Self {
        Self {
            point: PointDefaults {
                size_pt: None,
                shape: None,
                fill: None,
                stroke: None,
                stroke_width_pt: None,
                marker_outline_pt: None,
            },
            line: LineDefaults {
                stroke: None,
                linewidth_pt: None,
                cap: Cap::Butt,
                join: Join::Miter,
            },
            polygon: ShapeDefaults {
                fill: None,
                stroke: None,
                linewidth_pt: None,
                cap: Cap::Butt,
                join: Join::Miter,
            },
            text: TextDefaults {
                size_pt: None,
                font: FontSpec::default(),
                fill: None,
                anchor_x: None,
                anchor_y: None,
                bg_fill: None,
                bg_stroke: None,
                bg_linewidth_pt: None,
                tracking: 0.0,
                underline: false,
                strikethrough: false,
                text_stroke: None,
                text_linewidth_pt: None,
                markdown: false,
            },
        }
    }
}

/// Defaults for point marks.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PointDefaults {
    /// Marker diameter in pt when no `"size"` channel is bound.
    /// `None` reads [`DEFAULT_POINT_SIZE_PT`].
    pub size_pt: Option<f64>,
    /// Shape-registry name to use when no `"shape"` channel is
    /// bound. `None` reads [`DEFAULT_POINT_SHAPE`].
    pub shape: Option<Arc<str>>,
    /// Default fill color when no `"fill"` channel is bound.
    /// `None` = no fill rendered.
    pub fill: Option<ThemeColor>,
    /// Default stroke color when no `"stroke"` channel is bound.
    /// `None` = no stroke rendered.
    pub stroke: Option<ThemeColor>,
    /// Stroke width in pt for the marker outline when no
    /// `"linewidth"` channel is bound. `None` reads
    /// [`DEFAULT_LINEWIDTH_PT`].
    pub stroke_width_pt: Option<f64>,
    /// Stroke width in pt for marker shapes stamped into linetype
    /// dash patterns. `None` reads [`DEFAULT_MARKER_OUTLINE_PT`].
    pub marker_outline_pt: Option<f64>,
}

impl Default for PointDefaults {
    /// 5pt ink-filled circle marker, no outline. `fill` is populated
    /// so a point layer draws from x / y alone; a theme can still set
    /// it to `None` to require a fill channel.
    fn default() -> Self {
        Self {
            size_pt: Some(DEFAULT_POINT_SIZE_PT),
            shape: Some(Arc::from(DEFAULT_POINT_SHAPE)),
            fill: Some(ThemeColor::Ink),
            stroke: None,
            stroke_width_pt: Some(DEFAULT_LINEWIDTH_PT),
            marker_outline_pt: Some(DEFAULT_MARKER_OUTLINE_PT),
        }
    }
}

/// Defaults for stroke-only marks — lines, segments, curves.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LineDefaults {
    /// Stroke colour when no `"stroke"` channel is bound. Named
    /// `stroke` to match the channel name used throughout the API.
    pub stroke: Option<ThemeColor>,
    /// Stroke width in pt when no `"linewidth"` channel is bound.
    /// `None` reads [`DEFAULT_LINEWIDTH_PT`].
    pub linewidth_pt: Option<f64>,
    /// Stroke endpoint cap style.
    pub cap: Cap,
    /// Stroke segment join style.
    pub join: Join,
}

impl Default for LineDefaults {
    /// 1pt solid ink, butt cap, miter join. `stroke` is populated so
    /// a line layer draws from x / y alone; a theme can set it to
    /// `None` to require a stroke channel.
    fn default() -> Self {
        Self {
            stroke: Some(ThemeColor::Ink),
            linewidth_pt: Some(DEFAULT_LINEWIDTH_PT),
            cap: Cap::Butt,
            join: Join::Miter,
        }
    }
}

/// Defaults for filled-shape marks — polygons, rects, ellipses,
/// wedges, ribbons. Carries both fill and stroke defaults; either can
/// be `None` to suppress that piece of the rendering.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShapeDefaults {
    /// Default fill color when no `"fill"` channel is bound.
    /// `None` = no fill rendered.
    pub fill: Option<ThemeColor>,
    /// Default stroke color when no `"stroke"` channel is bound.
    /// `None` = no stroke rendered.
    pub stroke: Option<ThemeColor>,
    /// Stroke width in pt when no `"linewidth"` channel is bound.
    /// `None` reads [`DEFAULT_LINEWIDTH_PT`].
    pub linewidth_pt: Option<f64>,
    /// Stroke endpoint cap style.
    pub cap: Cap,
    /// Stroke segment join style.
    pub join: Join,
}

impl Default for ShapeDefaults {
    /// Ink fill, no stroke, 1pt butt-cap miter-join. `fill` is
    /// populated so a shape layer draws from its position channels
    /// alone; a theme can set it to `None` to require a fill channel.
    fn default() -> Self {
        Self {
            fill: Some(ThemeColor::Ink),
            stroke: None,
            linewidth_pt: Some(DEFAULT_LINEWIDTH_PT),
            cap: Cap::Butt,
            join: Join::Miter,
        }
    }
}

/// Defaults for text marks.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextDefaults {
    /// Font size in pt when no `"size"` channel is bound. `None`
    /// reads [`DEFAULT_TEXT_GEOM_SIZE_PT`].
    pub size_pt: Option<f64>,
    /// Font selection — family chain, weight, width, style, OpenType
    /// features and variable axes — when no `"weight"`-style channel
    /// is bound. Each [`FontSpec`] field is independent: a field left
    /// `None` falls back to the consumer's root text font, and an
    /// unset weight bottoms out at [`DEFAULT_GEOM_FONT_WEIGHT`].
    pub font: FontSpec,
    /// Default text fill colour when no `"fill"` channel is bound.
    /// `None` falls back to the palette's ink at draw time — the
    /// same floor the legend's text key reads. The default is an
    /// ink/paper [`ThemeColor::Contrast`], which flips per row
    /// against a data-driven `"bg_fill"`.
    pub fill: Option<ThemeColor>,
    /// `"anchor_x"` fallback (0 = left, 0.5 = center, 1 = right).
    /// `None` reads [`DEFAULT_GEOM_ANCHOR`].
    pub anchor_x: Option<f64>,
    /// `"anchor_y"` fallback (0 = top, 0.5 = center, 1 = bottom).
    /// `None` reads [`DEFAULT_GEOM_ANCHOR`].
    pub anchor_y: Option<f64>,
    /// Default background-rect fill colour. `None` = no background
    /// rendered.
    pub bg_fill: Option<ThemeColor>,
    /// Default background-rect stroke colour. `None` = no border
    /// rendered.
    pub bg_stroke: Option<ThemeColor>,
    /// Background outline stroke width in pt when no `"bg_linewidth"`
    /// channel is bound. `None` reads [`DEFAULT_LINEWIDTH_PT`].
    pub bg_linewidth_pt: Option<f64>,
    /// Letter spacing (tracking) in 1/1000 em when no `"tracking"`
    /// channel is bound — `20.0` is `0.02 em`. `0.0` is the natural
    /// font advance.
    pub tracking: f64,
    /// Underline the text when no `"underline"` channel is bound.
    pub underline: bool,
    /// Strike through the text when no `"strikethrough"` channel is
    /// bound.
    pub strikethrough: bool,
    /// Default per-glyph outline colour when no `"text_stroke"`
    /// channel is bound. `None` = no outline. Drawn behind the fill
    /// when both are present.
    pub text_stroke: Option<ThemeColor>,
    /// Default outline thickness in pt when no `"text_linewidth"`
    /// channel is bound. Has no effect unless `text_stroke` resolves
    /// to a colour. `None` reads [`DEFAULT_LINEWIDTH_PT`].
    pub text_linewidth_pt: Option<f64>,
    /// Interpret each row's `"text"` value as markdown-flavoured
    /// rich text (`**bold**`, `{.red x}`, headings, lists, blockquotes,
    /// …) and shape as a rich-text run
    /// when no `"markdown"` channel is bound. Off by default so
    /// existing labels render unchanged.
    pub markdown: bool,
}

impl Default for TextDefaults {
    /// 12pt regular dark-on-light text, centered, 1pt bg outline
    /// width. No background rect by default (caller-bound only).
    /// `fill` is an ink/paper contrast so a data-driven `"bg_fill"`
    /// flips the text per row to stay legible; text without a fill
    /// renders nothing, so the fallback is never `None`.
    fn default() -> Self {
        Self {
            size_pt: Some(DEFAULT_TEXT_GEOM_SIZE_PT),
            font: FontSpec {
                weight: Some(FontWeight(DEFAULT_GEOM_FONT_WEIGHT)),
                ..FontSpec::default()
            },
            fill: Some(ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper)),
            anchor_x: Some(DEFAULT_GEOM_ANCHOR),
            anchor_y: Some(DEFAULT_GEOM_ANCHOR),
            bg_fill: None,
            bg_stroke: None,
            bg_linewidth_pt: Some(DEFAULT_LINEWIDTH_PT),
            tracking: 0.0,
            underline: false,
            strikethrough: false,
            text_stroke: None,
            text_linewidth_pt: Some(DEFAULT_LINEWIDTH_PT),
            markdown: false,
        }
    }
}

// ─── Geom parts ─────────────────────────────────────────────────────────────
//
// The sparse mirrors a theme part carries. Every geom field whose
// `None` is itself meaningful (the channel-or-nothing colours, the
// numerics that fall back to the format constants) is tri-state in
// the part: `None` keeps the base, `Some(None)` sets the field's
// `None` (channel-or-nothing, or the constant), `Some(Some(_))`
// sets a value. Fields whose type is concrete (`cap`, `tracking`,
// `markdown`, …) are plain `Option` overrides.

/// Apply a tri-state part field: `None` keeps, `Some(v)` assigns.
macro_rules! apply_tri {
    ($dst:expr, $src:expr) => {
        if let Some(v) = &$src {
            $dst = v.clone();
        }
    };
}

/// Compose a tri-state part field, `own` over `base`.
macro_rules! merge_tri {
    ($own:expr, $base:expr) => {
        $own.clone().or_else(|| $base.clone())
    };
}

/// Compose a plain optional override, `own` over `base`.
macro_rules! merge_opt {
    ($own:expr, $base:expr) => {
        $own.clone().or_else(|| $base.clone())
    };
}

/// Sparse mirror of [`PointDefaults`], carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PointDefaultsPart {
    /// Point size: `None` keeps the base, `Some(None)` clears to
    /// [`DEFAULT_POINT_SIZE_PT`], `Some(Some(_))` sets.
    pub size_pt: Option<Option<f64>>,
    /// Marker shape name: `None` keeps, `Some(None)` clears to
    /// [`DEFAULT_POINT_SHAPE`], `Some(Some(_))` sets.
    pub shape: Option<Option<Arc<str>>>,
    /// Fill: `None` keeps, `Some(None)` sets channel-or-nothing,
    /// `Some(Some(_))` sets a default color.
    pub fill: Option<Option<ThemeColor>>,
    /// Stroke, same convention as `fill`.
    pub stroke: Option<Option<ThemeColor>>,
    /// Stroke width, same convention as `size_pt`.
    pub stroke_width_pt: Option<Option<f64>>,
    /// Stamped-marker outline width, same convention as `size_pt`
    /// (fallback [`DEFAULT_MARKER_OUTLINE_PT`]).
    pub marker_outline_pt: Option<Option<f64>>,
}

/// Sparse mirror of [`LineDefaults`], carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LineDefaultsPart {
    /// Stroke, same convention as [`PointDefaultsPart::fill`].
    pub stroke: Option<Option<ThemeColor>>,
    /// Line width, same convention as [`PointDefaultsPart::size_pt`]
    /// (fallback [`DEFAULT_LINEWIDTH_PT`]).
    pub linewidth_pt: Option<Option<f64>>,
    /// Optional line-cap override.
    pub cap: Option<Cap>,
    /// Optional line-join override.
    pub join: Option<Join>,
}

/// Sparse mirror of [`ShapeDefaults`], carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShapeDefaultsPart {
    /// Fill, same convention as [`PointDefaultsPart::fill`].
    pub fill: Option<Option<ThemeColor>>,
    /// Stroke, same convention as [`PointDefaultsPart::fill`].
    pub stroke: Option<Option<ThemeColor>>,
    /// Line width, same convention as [`PointDefaultsPart::size_pt`].
    pub linewidth_pt: Option<Option<f64>>,
    /// Optional line-cap override.
    pub cap: Option<Cap>,
    /// Optional line-join override.
    pub join: Option<Join>,
}

/// A sub-field of [`TextDefaults`]' font spec a
/// [`TextDefaultsPart`] clears back to no-opinion. `features` and
/// `variations` merge per tag, so they take no clear spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TextFontClear {
    /// The whole font spec.
    Font,
    /// `font.family`.
    Family,
    /// `font.weight`.
    Weight,
    /// `font.width`.
    Width,
    /// `font.style`.
    Style,
}

/// Sparse mirror of [`TextDefaults`], carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextDefaultsPart {
    /// Text size, same convention as [`PointDefaultsPart::size_pt`]
    /// (fallback [`DEFAULT_TEXT_GEOM_SIZE_PT`]).
    pub size_pt: Option<Option<f64>>,
    /// Optional font-spec override. Cascades per field over the
    /// base's `font` through [`FontSpec::cascade`], after
    /// [`TextDefaultsPart::font_clear`] is applied.
    pub font: Option<FontSpec>,
    /// Font sub-fields this part clears back to no-opinion, applied
    /// before `font` cascades.
    pub font_clear: Vec<TextFontClear>,
    /// Text color, same convention as [`PointDefaultsPart::fill`].
    pub fill: Option<Option<ThemeColor>>,
    /// Horizontal anchor, same convention as
    /// [`PointDefaultsPart::size_pt`] (fallback [`DEFAULT_GEOM_ANCHOR`]).
    pub anchor_x: Option<Option<f64>>,
    /// Vertical anchor, same convention as `anchor_x`.
    pub anchor_y: Option<Option<f64>>,
    /// Label background fill, same convention as
    /// [`PointDefaultsPart::fill`].
    pub bg_fill: Option<Option<ThemeColor>>,
    /// Label background outline color, same convention as
    /// [`PointDefaultsPart::fill`].
    pub bg_stroke: Option<Option<ThemeColor>>,
    /// Label background outline width, same convention as
    /// [`PointDefaultsPart::size_pt`].
    pub bg_linewidth_pt: Option<Option<f64>>,
    /// Optional tracking override.
    pub tracking: Option<f64>,
    /// Optional underline override.
    pub underline: Option<bool>,
    /// Optional strikethrough override.
    pub strikethrough: Option<bool>,
    /// Text outline color, same convention as
    /// [`PointDefaultsPart::fill`].
    pub text_stroke: Option<Option<ThemeColor>>,
    /// Text outline width, same convention as
    /// [`PointDefaultsPart::size_pt`].
    pub text_linewidth_pt: Option<Option<f64>>,
    /// Optional markdown override.
    pub markdown: Option<bool>,
}

macro_rules! geom_part_impl {
    ($part:ident, $full:ident, tri = [$($tri:ident),*], opt = [$($opt:ident),*] $(, $font:ident)?) => {
        impl $part {
            /// True when the part states nothing.
            pub fn is_empty(&self) -> bool {
                self == &$part::default()
            }

            /// Apply this override in place onto `defaults`.
            pub fn apply_to(&self, defaults: &mut $full) {
                $(apply_tri!(defaults.$tri, self.$tri);)*
                $(if let Some(v) = self.$opt {
                    defaults.$opt = v;
                })*
                $(
                let _ = stringify!($font);
                for clear in &self.font_clear {
                    clear_font(defaults, *clear);
                }
                if let Some(spec) = &self.font {
                    defaults.font = defaults.font.cascade(spec);
                }
                )?
            }

            /// The part that means "`self` layered over `base`".
            pub fn merged_over(&self, base: &Self) -> Self {
                Self {
                    $($tri: merge_tri!(self.$tri, base.$tri),)*
                    $($opt: merge_opt!(self.$opt, base.$opt),)*
                    $(
                    $font: merge_font_part(&self.font, &base.font),
                    font_clear: merge_font_clears(
                        &self.font_clear,
                        &base.font_clear,
                        self.font.as_ref(),
                    ),
                    )?
                }
            }
        }
    };
}

/// Clear one font sub-field on a [`TextDefaults`].
fn clear_font(defaults: &mut TextDefaults, field: TextFontClear) {
    match field {
        TextFontClear::Font => defaults.font = FontSpec::default(),
        TextFontClear::Family => defaults.font.family = None,
        TextFontClear::Weight => defaults.font.weight = None,
        TextFontClear::Width => defaults.font.width = None,
        TextFontClear::Style => defaults.font.style = None,
    }
}

/// The font spec that means "`own` layered over `base`".
fn merge_font_part(own: &Option<FontSpec>, base: &Option<FontSpec>) -> Option<FontSpec> {
    match (own, base) {
        (None, b) => b.clone(),
        (Some(o), Some(b)) => Some(b.cascade(o)),
        (Some(o), None) => Some(o.clone()),
    }
}

/// The clear list that means "`own` layered over `base`": the union,
/// except that a sub-field the overriding part's spec sets is no
/// longer cleared. A whole-spec clear survives — clears apply before
/// the cascade, so the overriding part's own sets still land.
fn merge_font_clears(
    own: &[TextFontClear],
    base: &[TextFontClear],
    own_spec: Option<&FontSpec>,
) -> Vec<TextFontClear> {
    let mut out: Vec<TextFontClear> = base.to_vec();
    for c in own {
        if !out.contains(c) {
            out.push(*c);
        }
    }
    if let Some(spec) = own_spec {
        out.retain(|c| match c {
            TextFontClear::Font => true,
            TextFontClear::Family => spec.family.is_none(),
            TextFontClear::Weight => spec.weight.is_none(),
            TextFontClear::Width => spec.width.is_none(),
            TextFontClear::Style => spec.style.is_none(),
        });
    }
    out
}

geom_part_impl!(
    PointDefaultsPart,
    PointDefaults,
    tri = [
        size_pt,
        shape,
        fill,
        stroke,
        stroke_width_pt,
        marker_outline_pt
    ],
    opt = []
);
geom_part_impl!(
    LineDefaultsPart,
    LineDefaults,
    tri = [stroke, linewidth_pt],
    opt = [cap, join]
);
geom_part_impl!(
    ShapeDefaultsPart,
    ShapeDefaults,
    tri = [fill, stroke, linewidth_pt],
    opt = [cap, join]
);
geom_part_impl!(
    TextDefaultsPart,
    TextDefaults,
    tri = [
        size_pt,
        fill,
        anchor_x,
        anchor_y,
        bg_fill,
        bg_stroke,
        bg_linewidth_pt,
        text_stroke,
        text_linewidth_pt
    ],
    opt = [tracking, underline, strikethrough, markdown],
    font
);

macro_rules! geom_sub_merge {
    ($own:expr, $base:expr) => {
        match (&$own, &$base) {
            (None, b) => b.clone(),
            (Some(o), Some(b)) => Some(o.merged_over(b)),
            (Some(o), None) => Some(o.clone()),
        }
    };
}

/// Sparse mirror of [`GeomTheme`], carried by theme parts. Each
/// sub-struct applies field-by-field, so a part that tweaks one
/// archetype's size leaves every other default alone.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GeomThemePart {
    /// Optional point-defaults override.
    pub point: Option<PointDefaultsPart>,
    /// Optional line-defaults override.
    pub line: Option<LineDefaultsPart>,
    /// Optional polygon-defaults override.
    pub polygon: Option<ShapeDefaultsPart>,
    /// Optional text-defaults override.
    pub text: Option<TextDefaultsPart>,
}

impl GeomThemePart {
    /// True when the part states nothing.
    pub fn is_empty(&self) -> bool {
        self == &GeomThemePart::default()
    }

    /// Apply this override in place onto `geom`, sub-struct by
    /// sub-struct.
    pub fn apply_to(&self, geom: &mut GeomTheme) {
        macro_rules! sub {
            ($name:ident) => {
                if let Some(ref part) = self.$name {
                    part.apply_to(&mut geom.$name);
                }
            };
        }
        sub!(point);
        sub!(line);
        sub!(polygon);
        sub!(text);
    }

    /// The part that means "`self` layered over `base`".
    pub fn merged_over(&self, base: &Self) -> Self {
        Self {
            point: geom_sub_merge!(self.point, base.point),
            line: geom_sub_merge!(self.line, base.line),
            polygon: geom_sub_merge!(self.polygon, base.polygon),
            text: geom_sub_merge!(self.text, base.text),
        }
    }
}

impl super::element::MergeOver for GeomThemePart {
    fn merged_over(&self, base: &Self) -> Self {
        GeomThemePart::merged_over(self, base)
    }
}
