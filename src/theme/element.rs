//! The three reusable element types — `TextElement`, `LineElement`,
//! `RectElement` — plus the `Element<T>` cascade wrapper and the
//! alignment enums.
//!
//! Every field on these element types is `Option<...>` — a `Some`
//! at any cascade layer wins, `None` falls through to the parent
//! layer, and ultimately to a per-type `ABSOLUTE_*` safety-net
//! constant. The cascade is per-field, so a `RectElement` that only
//! sets `linewidth_pt` inherits every other field from its parent
//! instead of clobbering them.
//!
//! ggplot2's `theme()` is built on a similar trio (`element_text`,
//! `element_line`, `element_rect`); we keep the structure because it
//! genuinely is the right factoring for chrome rendering. Where
//! ggplot2 had to collapse font choice into a four-variant `face`
//! field, our `TextElement` carries a full [`FontSpec`].

use std::sync::Arc;

use crate::filter::Filter;
use crate::style::LinetypeStep;
use kurbo::{Cap, Join};

use super::font::FontSpec;
use crate::length::{
    Length, MarginPart, DEFAULT_LINEWIDTH_PT, DEFAULT_TEXT_LINEHEIGHT, DEFAULT_TEXT_SIZE_PT,
};
use crate::palette::ThemeColor;
use crate::style::{HAlign, VAlign};

/// A single theme slot. `Inherit` walks up the inheritance chain to
/// the nearest `Set`; `Blank` hides the element (no draw call
/// emitted); `Set` overrides with a concrete value.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Element<T> {
    /// Walk up the inheritance chain.
    #[default]
    Inherit,
    /// Hide the element — the renderer skips its draw call entirely.
    Blank,
    /// Override with a concrete value.
    Set(T),
}

impl<T> Element<T> {
    /// `true` if this is `Element::Blank`.
    #[inline]
    pub fn is_blank(&self) -> bool {
        matches!(self, Element::Blank)
    }

    /// `true` if this is `Element::Inherit`.
    #[inline]
    pub fn is_inherit(&self) -> bool {
        matches!(self, Element::Inherit)
    }

    /// Borrow the inner value if this is `Element::Set`. `Inherit` and
    /// `Blank` both return `None`. Useful when the caller has already
    /// walked the inheritance chain and just wants the resolved
    /// element.
    #[inline]
    pub fn as_set(&self) -> Option<&T> {
        if let Element::Set(v) = self {
            Some(v)
        } else {
            None
        }
    }

    /// Resolve against a parent: if `self` is `Set`, return it;
    /// if `Blank`, surface as `None`; if `Inherit`, fall through to
    /// `parent`.
    ///
    /// `Blank` short-circuits — it deliberately does not walk further,
    /// because the user explicitly asked to hide the element.
    pub fn cascade<'a>(&'a self, parent: Option<&'a T>) -> Option<&'a T> {
        match self {
            Element::Set(v) => Some(v),
            Element::Blank => None,
            Element::Inherit => parent,
        }
    }
}

/// Which region a plot-level text slot (title / subtitle / caption)
/// aligns to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AlignTo {
    /// Align to the panel column only — a centered title sits over
    /// the plotting area regardless of left-axis chrome width. The
    /// default (mirrors ggplot2's `plot.title.position = "panel"`).
    #[default]
    Panel,
    /// Align to the full plot interior (everything inside
    /// `margin` + `padding`, including axis chrome and
    /// legends). A centered title sits over the whole figure.
    /// Mirrors ggplot2's `plot.title.position = "plot"`.
    Edge,
}

/// Text rotation — either an absolute angle or a semantic
/// orientation relative to the surface's baseline direction.
///
/// `Along` / `Across` let chrome elements pick up the baseline's
/// orientation automatically:
/// - **Straight baselines (Cartesian axes, colorbar rails)**:
///   `Along` renders the text as a single rotated string parallel
///   to the baseline — 0° on Top / Bottom, 90° on Left / Right
///   (text runs up the column). `Across` is perpendicular.
/// - **Curved baselines (polar angular axes — title and tick
///   labels)**: `Along` lays the text out **along the arc** via
///   text-on-path rendering, so each glyph sits at its own tangent
///   on the circle and the whole title / label curves with the
///   ring. `Across` orients each character radially. The chrome
///   renderer picks the text-on-path technique when the surface
///   it's drawing into is curved.
///
/// Absolute `Degrees` ignores the surface and rotates the text as
/// a single straight string by the given angle.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Rotation {
    /// Absolute rotation in degrees, applied around the text's
    /// anchor. Positive = counterclockwise. Renders as a single
    /// straight string regardless of surface curvature.
    Degrees(f32),
    /// Aligned with the baseline direction. Straight baseline →
    /// single rotation matching the baseline angle. Curved
    /// baseline → text laid out along the curve via text-on-path.
    Along,
    /// Perpendicular to the baseline direction. Straight baseline
    /// → single rotation 90° off the baseline. Curved baseline →
    /// each character oriented perpendicular to the curve at its
    /// position (radial-outward on a polar ring).
    Across,
}

impl Default for Rotation {
    /// `Degrees(0.0)` — no rotation. `Along` / `Across` need a
    /// baseline to resolve against, so they aren't the right
    /// default for a free-floating `TextElement`.
    fn default() -> Self {
        Rotation::Degrees(0.0)
    }
}

impl Rotation {
    /// Resolve to an absolute angle in degrees, given the baseline
    /// direction (also in degrees, with 0° = pointing right / east
    /// and increasing counterclockwise). For `Degrees(d)` returns
    /// `d` regardless of baseline; for `Along` returns `baseline_deg`;
    /// for `Across` returns `baseline_deg + 90`.
    #[inline]
    pub fn resolve(self, baseline_deg: f32) -> f32 {
        match self {
            Rotation::Degrees(d) => d,
            Rotation::Along => baseline_deg,
            Rotation::Across => baseline_deg + 90.0,
        }
    }
}

/// Text styling — font selection, colour, size, alignment, rotation,
/// line height, margin.
///
/// Every field is `Option<...>` so an override can set just the
/// fields it cares about, with the rest cascading through the
/// parent chain. After cascading, callers fall through to
/// [`text_concrete_defaults`] for any remaining `None`s.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextElement {
    /// Font specification. Each `FontSpec` field cascades
    /// independently — a child can override weight while inheriting
    /// family.
    pub font: FontSpec,
    /// Ink colour. Resolved against the theme's palette at draw time.
    pub color: Option<ThemeColor>,
    /// Font size. Resolves against the inherited parent's resolved
    /// size — `Rel(1.5)` = 1.5× the parent.
    pub size_pt: Option<Length>,
    /// Horizontal alignment within the slot.
    pub align: Option<HAlign>,
    /// Vertical alignment within the slot.
    pub valign: Option<VAlign>,
    /// Rotation — absolute degrees, or `Along` / `Across` to follow
    /// the surface's baseline direction.
    pub angle: Option<Rotation>,
    /// Line height — typically `Rel(1.2)` (120% of the resolved size).
    pub lineheight: Option<Length>,
    /// Letter spacing (tracking). `Length::Rel(m)` is `m` em — the
    /// usual way to express it, since tracking is a fraction of the
    /// font size; `Length::Abs(pt)` pins it to absolute pt instead.
    /// Either resolves to the 1/1000-em unit the shaper takes.
    /// `Abs(0.0)` (the default) is the natural font advance.
    pub tracking: Option<Length>,
    /// Underline the text. Position and thickness are taken from the
    /// font's reported metrics.
    pub underline: Option<bool>,
    /// Strike through the text. Position and thickness are taken from
    /// the font's reported metrics.
    pub strikethrough: Option<bool>,
    /// Margin around the text block. Sparse per side: a `Some` side
    /// overrides, a `None` side inherits the parent's side, so
    /// changing the bottom margin never restates the other three.
    pub margin: Option<MarginPart>,
    /// Per-glyph outline color. `None` renders no outline — the one
    /// field [`text_concrete_defaults`] leaves unset, since a concrete
    /// value here would halo every string in the figure. A child layer
    /// therefore cannot clear an outline a parent set by writing
    /// `None`; set `text_linewidth_pt` to `Abs(0.0)` instead.
    ///
    /// Mirrors the `"text_stroke"` channel on the text geoms.
    pub text_stroke: Option<ThemeColor>,
    /// Outline thickness. Resolves against [`DEFAULT_LINEWIDTH_PT`],
    /// the parent every other linewidth in the theme resolves against,
    /// so `Rel(2.0)` is twice the standard hairline rather than a
    /// multiple of the font size. Has no effect unless `text_stroke`
    /// resolves to a color.
    ///
    /// The stroke centres on the glyph contour and does not grow the
    /// text's measured box, matching the text geoms — a deliberately
    /// heavy outline needs clearance from `margin`, which is measured.
    pub text_linewidth_pt: Option<Length>,
    /// Interpret the slot's string as markdown-flavoured rich text and
    /// shape it through the rich-text pipeline
    /// (styled by the `crate::rich` style sheets). Off by default so every
    /// existing chrome label renders unchanged.
    ///
    /// When on, the slot's [`crate::theme::Theme::rich_text`]
    /// style sheet drives the markdown styling; the `TextElement`'s
    /// resolved font / colour / size / letter-spacing feed into the
    /// rich run's base style so plain-text fragments still inherit
    /// the slot's ambient look.
    ///
    /// Text-outline (`text_stroke` / `text_linewidth_pt`) is not
    /// applied on markdown slots — the rich pipeline doesn't expose
    /// a glyph-outline surface. Chrome renderers fall back to plain
    /// text when an outline is needed on the same slot.
    pub markdown: Option<bool>,
    /// Filter effect applied to the drawn element (see
    /// [`crate::filter`]). `None` renders unfiltered. A renderer honors
    /// the primitives it can and degrades the rest with a warning.
    pub filter: Option<Filter>,
}

impl TextElement {
    /// Merge `self` over `parent`: per-field, `self`'s `Some` wins;
    /// `None` falls through to `parent`'s value. `font` cascades
    /// through [`FontSpec::cascade`] (each `FontSpec` field merges
    /// independently; feature / variation lists merge by tag).
    pub fn cascade(&self, parent: &Self) -> Self {
        Self {
            font: parent.font.cascade(&self.font),
            color: self.color.clone().or_else(|| parent.color.clone()),
            size_pt: self.size_pt.or(parent.size_pt),
            align: self.align.or(parent.align),
            valign: self.valign.or(parent.valign),
            angle: self.angle.or(parent.angle),
            lineheight: self.lineheight.or(parent.lineheight),
            tracking: self.tracking.or(parent.tracking),
            underline: self.underline.or(parent.underline),
            strikethrough: self.strikethrough.or(parent.strikethrough),
            margin: match (&self.margin, &parent.margin) {
                (Some(s), Some(p)) => Some(s.cascade(p)),
                (Some(s), None) => Some(*s),
                (None, p) => *p,
            },
            text_stroke: self
                .text_stroke
                .clone()
                .or_else(|| parent.text_stroke.clone()),
            text_linewidth_pt: self.text_linewidth_pt.or(parent.text_linewidth_pt),
            markdown: self.markdown.or(parent.markdown),
            filter: self.filter.clone().or_else(|| parent.filter.clone()),
        }
    }
}

/// Concrete fallback values for a `TextElement` — 10pt regular ink
/// text, centered, no rotation, 1.2× lineheight, zero margin, no
/// glyph outline. Used as the safety net for any field still `None`
/// after cascading.
///
/// `text_stroke` is the single field left `None`: it is a terminal
/// value meaning "fill only", not a hole to fill, so chrome reads it
/// directly rather than through the `.expect("… default")` pattern the
/// other fields use.
fn build_text_concrete_defaults() -> TextElement {
    TextElement {
        font: FontSpec::default(),
        // Ink against a paper backdrop — indistinguishable from plain
        // `Ink` anywhere the backdrop is paper, but legible by
        // construction wherever the element knows a darker backdrop
        // (a filled table cell) and resolves against it.
        color: Some(ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper)),
        size_pt: Some(Length::Abs(DEFAULT_TEXT_SIZE_PT)),
        align: Some(HAlign::Center),
        valign: Some(VAlign::Middle),
        angle: Some(Rotation::default()),
        lineheight: Some(Length::Rel(DEFAULT_TEXT_LINEHEIGHT)),
        tracking: Some(Length::Abs(0.0)),
        underline: Some(false),
        strikethrough: Some(false),
        margin: Some(MarginPart::ZERO),
        text_stroke: None,
        text_linewidth_pt: Some(Length::Abs(DEFAULT_LINEWIDTH_PT)),
        markdown: Some(false),
        filter: None,
    }
}

/// Stroke styling — colour, width, dash pattern, cap, join.
///
/// Every field is `Option<...>` so an override can set just the
/// fields it cares about, with the rest cascading through the
/// parent chain. After cascading, callers fall through to
/// [`line_concrete_defaults`] for any remaining `None`s.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LineElement {
    /// Stroke colour.
    pub color: Option<ThemeColor>,
    /// Stroke width. Resolves against the inherited parent's resolved
    /// linewidth — `Rel(2.0)` = twice the parent.
    pub linewidth_pt: Option<Length>,
    /// Dash pattern. Empty = solid stroke. Reuses the same
    /// `LinetypeStep` machinery the geom layer already ships.
    pub linetype: Option<Arc<[LinetypeStep]>>,
    /// Single or double stroke. `None` resolves to
    /// [`LineStyle::Single`].
    pub style: Option<LineStyle>,
    /// Line end cap.
    pub cap: Option<Cap>,
    /// Line join.
    pub join: Option<Join>,
    /// Filter effect applied to the stroked line (see [`crate::filter`]).
    /// `None` renders unfiltered.
    pub filter: Option<Filter>,
}

/// How a themed line is stroked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LineStyle {
    /// One stroke at the line's width.
    #[default]
    Single,
    /// Two parallel strokes, each a third of the line's width set a
    /// third apart — the CSS `border-style: double` decomposition.
    /// Defined for straight segments and rect outlines (every place
    /// a themed line is drawn); a double frame's corners miter
    /// because each sub-stroke's own joins do.
    Double,
}

impl LineStyle {
    /// The sub-strokes a line of `width` decomposes into, as
    /// `(sub_width, offset)` pairs: one for `Single` at offset zero,
    /// two for `Double` at ±⅓ of the width. Iterate it directly, or
    /// read it as a slice.
    pub fn substrokes(self, width: f64) -> Substrokes {
        match self {
            LineStyle::Single => Substrokes {
                strokes: [(width, 0.0), (0.0, 0.0)],
                len: 1,
            },
            LineStyle::Double => Substrokes {
                strokes: [(width / 3.0, -width / 3.0), (width / 3.0, width / 3.0)],
                len: 2,
            },
        }
    }

    /// The number of sub-strokes the style decomposes into.
    pub fn count(self) -> usize {
        match self {
            LineStyle::Single => 1,
            LineStyle::Double => 2,
        }
    }
}

/// The `(sub_width, offset)` pairs a [`LineStyle`] strokes as — see
/// [`LineStyle::substrokes`]. Dereferences to a slice holding exactly
/// the style's sub-strokes.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Substrokes {
    strokes: [(f64, f64); 2],
    len: usize,
}

impl std::ops::Deref for Substrokes {
    type Target = [(f64, f64)];

    fn deref(&self) -> &Self::Target {
        &self.strokes[..self.len]
    }
}

impl IntoIterator for Substrokes {
    type Item = (f64, f64);
    type IntoIter = std::iter::Take<std::array::IntoIter<(f64, f64), 2>>;

    fn into_iter(self) -> Self::IntoIter {
        self.strokes.into_iter().take(self.len)
    }
}

impl LineElement {
    /// Merge `self` over `parent`: per-field, `self`'s `Some` wins;
    /// `None` falls through to `parent`'s value.
    pub fn cascade(&self, parent: &Self) -> Self {
        Self {
            color: self.color.clone().or_else(|| parent.color.clone()),
            linewidth_pt: self.linewidth_pt.or(parent.linewidth_pt),
            linetype: self.linetype.clone().or_else(|| parent.linetype.clone()),
            style: self.style.or(parent.style),
            cap: self.cap.or(parent.cap),
            join: self.join.or(parent.join),
            filter: self.filter.clone().or_else(|| parent.filter.clone()),
        }
    }
}

/// Concrete fallback values for a `LineElement` — 1pt solid ink
/// line, butt cap, miter join. Used as the safety net for any
/// field still `None` after cascading.
fn build_line_concrete_defaults() -> LineElement {
    LineElement {
        color: Some(ThemeColor::Ink),
        linewidth_pt: Some(Length::Abs(DEFAULT_LINEWIDTH_PT)),
        linetype: Some(Arc::from([])),
        style: Some(LineStyle::Single),
        cap: Some(Cap::Butt),
        join: Some(Join::Miter),
        filter: None,
    }
}

/// Filled-rectangle styling — fill, border colour, border width, border
/// dash, corner radius.
///
/// Every field is `Option<...>` so an override can set just the
/// fields it cares about, with the rest cascading through the
/// parent chain. After cascading, callers fall through to
/// [`rect_concrete_defaults`] for any remaining `None`s.
///
/// **Fill semantics quirk:** `fill` after cascading represents the
/// resolved fill colour. `None` after cascading means **no fill
/// drawn** (transparent interior). [`rect_concrete_defaults`]
/// preserves that semantic by leaving `fill` itself wrapped in
/// `Some(Some(...))` — the inner `Option` carries the
/// transparent-vs-paper distinction.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RectElement {
    /// Fill colour. Cascade resolves through layers per-field; the
    /// final resolved `Option<ThemeColor>` is `None` → no fill (the
    /// interior stays transparent), `Some(c)` → fill with `c`.
    pub fill: Option<ThemeColor>,
    /// Border colour. Ignored when `linewidth_pt` resolves to 0. A
    /// `Some` side in `border_colors` overrides it on that side.
    pub color: Option<ThemeColor>,
    /// Border width. `Abs(0.0)` = no border drawn.
    pub linewidth_pt: Option<Length>,
    /// Border dash pattern. Empty = solid border. A `Some` side in
    /// `border_linetypes` overrides it on that side.
    pub linetype: Option<Arc<[LinetypeStep]>>,
    /// Single or double border. A `Some` side in `border_styles`
    /// overrides it on that side; `None` everywhere resolves to
    /// [`LineStyle::Single`].
    pub style: Option<LineStyle>,
    /// Per-side border widths, `[top, right, bottom, left]`. A `Some`
    /// side overrides `linewidth_pt` on that side; a `None` side falls
    /// back to `linewidth_pt`.
    pub border_widths_pt: Option<[Option<Length>; 4]>,
    /// Per-side border colours, `[top, right, bottom, left]`. A `Some`
    /// side overrides `color` on that side; a `None` side falls back
    /// to `color`.
    pub border_colors: Option<[Option<ThemeColor>; 4]>,
    /// Per-side border dash patterns, `[top, right, bottom, left]`. A
    /// `Some` side overrides `linetype` on that side; a `None` side
    /// falls back to `linetype`.
    pub border_linetypes: Option<[Option<Arc<[LinetypeStep]>>; 4]>,
    /// Per-side border styles, `[top, right, bottom, left]`. A `Some`
    /// side overrides `style` on that side; a `None` side falls back
    /// to `style`.
    pub border_styles: Option<[Option<LineStyle>; 4]>,
    /// Corner radius. `Abs(0.0)` = sharp corners.
    pub corner_radius: Option<Length>,
    /// Filter effect applied to the rect element (see [`crate::filter`]) —
    /// a drop shadow under a panel is the canonical use. `None` renders
    /// unfiltered.
    pub filter: Option<Filter>,
}

impl RectElement {
    /// Merge `self` over `parent`: per-field, `self`'s `Some` wins;
    /// `None` falls through to `parent`'s value.
    pub fn cascade(&self, parent: &Self) -> Self {
        Self {
            fill: self.fill.clone().or_else(|| parent.fill.clone()),
            color: self.color.clone().or_else(|| parent.color.clone()),
            linewidth_pt: self.linewidth_pt.or(parent.linewidth_pt),
            linetype: self.linetype.clone().or_else(|| parent.linetype.clone()),
            style: self.style.or(parent.style),
            // A layer that sets its own `linewidth_pt` re-anchors the
            // per-side fallback: its `None` sides stay `None` rather
            // than inheriting the parent's per-side values — whether
            // it sets a per-side array of its own or none at all — so
            // a parent zeroing a side can't silence a child that set
            // a width and left the side unset. `side_widths_pt` then
            // resolves the `None` against the merged `linewidth_pt`,
            // which is this layer's.
            border_widths_pt: match (&self.border_widths_pt, &parent.border_widths_pt) {
                (Some(s), Some(p)) => Some(std::array::from_fn(|i| {
                    s[i].or(if self.linewidth_pt.is_some() {
                        None
                    } else {
                        p[i]
                    })
                })),
                (Some(s), None) => Some(*s),
                (None, _) if self.linewidth_pt.is_some() => None,
                (None, p) => *p,
            },
            // Same re-anchor rule as the widths, with `color` /
            // `linetype` as each side's scalar fallback.
            border_colors: match (&self.border_colors, &parent.border_colors) {
                (Some(s), Some(p)) => Some(std::array::from_fn(|i| {
                    s[i].clone().or(if self.color.is_some() {
                        None
                    } else {
                        p[i].clone()
                    })
                })),
                (Some(s), None) => Some(s.clone()),
                (None, _) if self.color.is_some() => None,
                (None, p) => p.clone(),
            },
            border_linetypes: match (&self.border_linetypes, &parent.border_linetypes) {
                (Some(s), Some(p)) => Some(std::array::from_fn(|i| {
                    s[i].clone().or(if self.linetype.is_some() {
                        None
                    } else {
                        p[i].clone()
                    })
                })),
                (Some(s), None) => Some(s.clone()),
                (None, _) if self.linetype.is_some() => None,
                (None, p) => p.clone(),
            },
            // Same re-anchor rule, with `style` as each side's scalar
            // fallback.
            border_styles: match (&self.border_styles, &parent.border_styles) {
                (Some(s), Some(p)) => Some(std::array::from_fn(|i| {
                    s[i].or(if self.style.is_some() { None } else { p[i] })
                })),
                (Some(s), None) => Some(*s),
                (None, _) if self.style.is_some() => None,
                (None, p) => *p,
            },
            corner_radius: self.corner_radius.or(parent.corner_radius),
            filter: self.filter.clone().or_else(|| parent.filter.clone()),
        }
    }

    /// The effective border width per side, `[top, right, bottom,
    /// left]`: `border_widths_pt` where a side is set, `linewidth_pt`
    /// elsewhere. A `None` side draws no border there.
    pub fn side_widths_pt(&self) -> [Option<Length>; 4] {
        match &self.border_widths_pt {
            Some(per_side) => std::array::from_fn(|i| per_side[i].or(self.linewidth_pt)),
            None => [self.linewidth_pt; 4],
        }
    }

    /// The effective border colour per side, `[top, right, bottom,
    /// left]`: `border_colors` where a side is set, `color` elsewhere.
    pub fn side_colors(&self) -> [Option<ThemeColor>; 4] {
        match &self.border_colors {
            Some(per_side) => {
                std::array::from_fn(|i| per_side[i].clone().or_else(|| self.color.clone()))
            }
            None => std::array::from_fn(|_| self.color.clone()),
        }
    }

    /// The effective border dash pattern per side, `[top, right,
    /// bottom, left]`: `border_linetypes` where a side is set,
    /// `linetype` elsewhere.
    pub fn side_linetypes(&self) -> [Option<Arc<[LinetypeStep]>>; 4] {
        match &self.border_linetypes {
            Some(per_side) => {
                std::array::from_fn(|i| per_side[i].clone().or_else(|| self.linetype.clone()))
            }
            None => std::array::from_fn(|_| self.linetype.clone()),
        }
    }

    /// The effective border style per side, `[top, right, bottom,
    /// left]`: `border_styles` where a side is set, `style`
    /// elsewhere. `None` resolves to [`LineStyle::Single`].
    pub fn side_styles(&self) -> [Option<LineStyle>; 4] {
        match &self.border_styles {
            Some(per_side) => std::array::from_fn(|i| per_side[i].or(self.style)),
            None => [self.style; 4],
        }
    }
}

/// Concrete fallback values for a `RectElement` — paper fill, ink
/// border, 1pt border width, solid stroke, sharp corners. Used as
/// the safety net for any field still `None` after cascading.
fn build_rect_concrete_defaults() -> RectElement {
    RectElement {
        fill: Some(ThemeColor::Paper),
        color: Some(ThemeColor::Ink),
        linewidth_pt: Some(Length::Abs(1.0)),
        linetype: Some(Arc::from([])),
        style: Some(LineStyle::Single),
        border_widths_pt: None,
        border_colors: None,
        border_linetypes: None,
        border_styles: None,
        corner_radius: Some(Length::Abs(0.0)),
        filter: None,
    }
}

/// Built once. The chrome cascade asks for these on every text, line
/// and rect slot it resolves — several times per slot per frame — and
/// each construction allocates (`FontSpec` carries two `Vec`s, the
/// linetype an `Arc`).
static TEXT_CONCRETE_DEFAULTS: std::sync::LazyLock<TextElement> =
    std::sync::LazyLock::new(build_text_concrete_defaults);

/// Bottom-of-cascade concrete values for a [`TextElement`]. Any field still
/// `None` after the cascade picks up its fallback here.
pub fn text_concrete_defaults() -> TextElement {
    TEXT_CONCRETE_DEFAULTS.clone()
}

/// Built once. The chrome cascade asks for these on every text, line
/// and rect slot it resolves — several times per slot per frame — and
/// each construction allocates (`FontSpec` carries two `Vec`s, the
/// linetype an `Arc`).
static LINE_CONCRETE_DEFAULTS: std::sync::LazyLock<LineElement> =
    std::sync::LazyLock::new(build_line_concrete_defaults);

/// Bottom-of-cascade concrete values for a [`LineElement`]. Any field still
/// `None` after the cascade picks up its fallback here.
pub fn line_concrete_defaults() -> LineElement {
    LINE_CONCRETE_DEFAULTS.clone()
}

/// Built once. The chrome cascade asks for these on every text, line
/// and rect slot it resolves — several times per slot per frame — and
/// each construction allocates (`FontSpec` carries two `Vec`s, the
/// linetype an `Arc`).
static RECT_CONCRETE_DEFAULTS: std::sync::LazyLock<RectElement> =
    std::sync::LazyLock::new(build_rect_concrete_defaults);

/// Bottom-of-cascade concrete values for a [`RectElement`]. Any field still
/// `None` after the cascade picks up its fallback here.
pub fn rect_concrete_defaults() -> RectElement {
    RECT_CONCRETE_DEFAULTS.clone()
}

// ─── Element parts — the sparse mirrors a `ThemePart` carries ───────────────
//
// A part sets fields (`value`, merged per field over the base) and
// clears fields (`clears`, applied after the merge), so anything a
// hand-authored override or a YAML document can say about an element
// is representable: set, keep, or clear-to-no-opinion. Parts compose
// with [`merged_over`](TextElementPart::merged_over), which is what
// layering one override over another (an `extends` chain of YAML
// parts) means.

/// A field of [`TextElement`] a [`TextElementPart`] clears back to
/// no-opinion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TextElementClear {
    /// The whole font spec.
    Font,
    /// `font.family`.
    FontFamily,
    /// `font.weight`.
    FontWeight,
    /// `font.width`.
    FontWidth,
    /// `font.style`.
    FontStyle,
    /// `color`.
    Color,
    /// `size_pt`.
    Size,
    /// `align`.
    Align,
    /// `valign`.
    Valign,
    /// `angle`.
    Angle,
    /// `lineheight`.
    Lineheight,
    /// `tracking`.
    Tracking,
    /// `underline`.
    Underline,
    /// `strikethrough`.
    Strikethrough,
    /// `margin`.
    Margin,
    /// `text_stroke`.
    TextStroke,
    /// `text_linewidth_pt`.
    TextLinewidth,
    /// `markdown`.
    Markdown,
    /// `filter`.
    Filter,
}

/// A field of [`LineElement`] a [`LineElementPart`] clears back to
/// no-opinion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LineElementClear {
    /// `color`.
    Color,
    /// `linewidth_pt`.
    Width,
    /// `linetype`.
    Linetype,
    /// `style`.
    Style,
    /// `cap`.
    Cap,
    /// `join`.
    Join,
    /// `filter`.
    Filter,
}

/// A field of [`RectElement`] a [`RectElementPart`] clears back to
/// no-opinion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RectElementClear {
    /// `fill`.
    Fill,
    /// `color`.
    Color,
    /// `linewidth_pt`.
    Width,
    /// `linetype`.
    Linetype,
    /// `style`.
    Style,
    /// `corner_radius`.
    CornerRadius,
    /// `filter`.
    Filter,
}

impl TextElement {
    /// Clear `field` back to `None`, dropping whatever the cascade
    /// supplied.
    pub fn clear(&mut self, field: TextElementClear) {
        match field {
            TextElementClear::Font => self.font = FontSpec::default(),
            TextElementClear::FontFamily => self.font.family = None,
            TextElementClear::FontWeight => self.font.weight = None,
            TextElementClear::FontWidth => self.font.width = None,
            TextElementClear::FontStyle => self.font.style = None,
            TextElementClear::Color => self.color = None,
            TextElementClear::Size => self.size_pt = None,
            TextElementClear::Align => self.align = None,
            TextElementClear::Valign => self.valign = None,
            TextElementClear::Angle => self.angle = None,
            TextElementClear::Lineheight => self.lineheight = None,
            TextElementClear::Tracking => self.tracking = None,
            TextElementClear::Underline => self.underline = None,
            TextElementClear::Strikethrough => self.strikethrough = None,
            TextElementClear::Margin => self.margin = None,
            TextElementClear::TextStroke => self.text_stroke = None,
            TextElementClear::TextLinewidth => self.text_linewidth_pt = None,
            TextElementClear::Markdown => self.markdown = None,
            TextElementClear::Filter => self.filter = None,
        }
    }
}

impl LineElement {
    /// Clear `field` back to `None`, dropping whatever the cascade
    /// supplied.
    pub fn clear(&mut self, field: LineElementClear) {
        match field {
            LineElementClear::Color => self.color = None,
            LineElementClear::Width => self.linewidth_pt = None,
            LineElementClear::Linetype => self.linetype = None,
            LineElementClear::Style => self.style = None,
            LineElementClear::Cap => self.cap = None,
            LineElementClear::Join => self.join = None,
            LineElementClear::Filter => self.filter = None,
        }
    }
}

impl RectElement {
    /// Clear `field` back to `None`, dropping whatever the cascade
    /// supplied.
    pub fn clear(&mut self, field: RectElementClear) {
        match field {
            RectElementClear::Fill => self.fill = None,
            RectElementClear::Color => self.color = None,
            RectElementClear::Width => self.linewidth_pt = None,
            RectElementClear::Linetype => self.linetype = None,
            RectElementClear::Style => self.style = None,
            RectElementClear::CornerRadius => self.corner_radius = None,
            RectElementClear::Filter => self.filter = None,
        }
    }
}

/// The per-field composition of two clear lists: a field `sets`
/// reports as now-set is no longer cleared.
fn compose_clears<C: Copy + Eq>(own: &[C], base: &[C], sets: impl Fn(C) -> bool) -> Vec<C> {
    let mut out: Vec<C> = base.iter().copied().filter(|&c| !sets(c)).collect();
    for &c in own {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Sparse mirror of [`TextElement`] carried by theme parts: fields to
/// set, fields to clear, nothing else.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TextElementPart {
    /// Fields to set; `None` fields keep the base's value.
    pub value: TextElement,
    /// Fields to clear to no-opinion, applied after `value` merges.
    pub clears: Vec<TextElementClear>,
}

impl TextElementPart {
    /// True when the part neither sets nor clears anything.
    pub fn is_empty(&self) -> bool {
        self.clears.is_empty() && self.value == TextElement::default()
    }

    /// The element `self` produces applied over `base`.
    pub fn applied(&self, base: &TextElement) -> TextElement {
        let mut merged = self.value.cascade(base);
        for &field in &self.clears {
            merged.clear(field);
        }
        merged
    }
}

impl ElementPartOf for TextElementPart {
    type Base = TextElement;
    fn apply_to(&self, base: &mut TextElement) {
        *base = self.applied(base);
    }
}

impl MergeOver for TextElementPart {
    /// Values cascade, and a field `self` sets is no longer cleared by
    /// `base`.
    fn merged_over(&self, base: &Self) -> Self {
        let sets = |field: TextElementClear| match field {
            TextElementClear::Font => false,
            TextElementClear::FontFamily => self.value.font.family.is_some(),
            TextElementClear::FontWeight => self.value.font.weight.is_some(),
            TextElementClear::FontWidth => self.value.font.width.is_some(),
            TextElementClear::FontStyle => self.value.font.style.is_some(),
            TextElementClear::Color => self.value.color.is_some(),
            TextElementClear::Size => self.value.size_pt.is_some(),
            TextElementClear::Align => self.value.align.is_some(),
            TextElementClear::Valign => self.value.valign.is_some(),
            TextElementClear::Angle => self.value.angle.is_some(),
            TextElementClear::Lineheight => self.value.lineheight.is_some(),
            TextElementClear::Tracking => self.value.tracking.is_some(),
            TextElementClear::Underline => self.value.underline.is_some(),
            TextElementClear::Strikethrough => self.value.strikethrough.is_some(),
            TextElementClear::Margin => self.value.margin.is_some(),
            TextElementClear::TextStroke => self.value.text_stroke.is_some(),
            TextElementClear::TextLinewidth => self.value.text_linewidth_pt.is_some(),
            TextElementClear::Markdown => self.value.markdown.is_some(),
            TextElementClear::Filter => self.value.filter.is_some(),
        };
        Self {
            value: self.value.cascade(&base.value),
            clears: compose_clears(&self.clears, &base.clears, sets),
        }
    }
}

/// Sparse mirror of [`LineElement`] carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LineElementPart {
    /// Fields to set; `None` fields keep the base's value.
    pub value: LineElement,
    /// Fields to clear to no-opinion, applied after `value` merges.
    pub clears: Vec<LineElementClear>,
}

impl LineElementPart {
    /// True when the part neither sets nor clears anything.
    pub fn is_empty(&self) -> bool {
        self.clears.is_empty() && self.value == LineElement::default()
    }

    /// The element `self` produces applied over `base`.
    pub fn applied(&self, base: &LineElement) -> LineElement {
        let mut merged = self.value.cascade(base);
        for &field in &self.clears {
            merged.clear(field);
        }
        merged
    }
}

impl ElementPartOf for LineElementPart {
    type Base = LineElement;
    fn apply_to(&self, base: &mut LineElement) {
        *base = self.applied(base);
    }
}

impl MergeOver for LineElementPart {
    /// Values cascade, and a field `self` sets is no longer cleared by
    /// `base`.
    fn merged_over(&self, base: &Self) -> Self {
        let sets = |field: LineElementClear| match field {
            LineElementClear::Color => self.value.color.is_some(),
            LineElementClear::Width => self.value.linewidth_pt.is_some(),
            LineElementClear::Linetype => self.value.linetype.is_some(),
            LineElementClear::Style => self.value.style.is_some(),
            LineElementClear::Cap => self.value.cap.is_some(),
            LineElementClear::Join => self.value.join.is_some(),
            LineElementClear::Filter => self.value.filter.is_some(),
        };
        Self {
            value: self.value.cascade(&base.value),
            clears: compose_clears(&self.clears, &base.clears, sets),
        }
    }
}

/// Sparse mirror of [`RectElement`] carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RectElementPart {
    /// Fields to set; `None` fields keep the base's value.
    pub value: RectElement,
    /// Fields to clear to no-opinion, applied after `value` merges.
    pub clears: Vec<RectElementClear>,
}

impl RectElementPart {
    /// True when the part neither sets nor clears anything.
    pub fn is_empty(&self) -> bool {
        self.clears.is_empty() && self.value == RectElement::default()
    }

    /// The element `self` produces applied over `base`.
    pub fn applied(&self, base: &RectElement) -> RectElement {
        let mut merged = self.value.cascade(base);
        for &field in &self.clears {
            merged.clear(field);
        }
        merged
    }
}

impl ElementPartOf for RectElementPart {
    type Base = RectElement;
    fn apply_to(&self, base: &mut RectElement) {
        *base = self.applied(base);
    }
}

impl MergeOver for RectElementPart {
    /// Values cascade, and a field `self` sets is no longer cleared by
    /// `base`.
    fn merged_over(&self, base: &Self) -> Self {
        let sets = |field: RectElementClear| match field {
            RectElementClear::Fill => self.value.fill.is_some(),
            RectElementClear::Color => self.value.color.is_some(),
            RectElementClear::Width => self.value.linewidth_pt.is_some(),
            RectElementClear::Linetype => self.value.linetype.is_some(),
            RectElementClear::Style => self.value.style.is_some(),
            RectElementClear::CornerRadius => self.value.corner_radius.is_some(),
            RectElementClear::Filter => self.value.filter.is_some(),
        };
        Self {
            value: self.value.cascade(&base.value),
            clears: compose_clears(&self.clears, &base.clears, sets),
        }
    }
}

// ─── The merge contract ─────────────────────────────────────────────────────
//
// Two traits cover every merge in the tree. `MergeOver` is layering:
// one value over a same-typed value underneath it, per field. Sparse
// parts implement it as part-on-part composition (an `extends` chain
// of YAML parts, or stacked overrides), part containers slot by slot,
// and the concrete element types as their per-field cascade.
// `ElementPartOf` adds application: an element part merging itself
// into the concrete element it mirrors. The free functions below
// lift both over `Element<_>` slots and `Option<_>` fields.

/// Layering of a value over a same-typed value underneath it.
pub(crate) trait MergeOver {
    /// The value that means "`self` layered over `base`": what `self`
    /// states wins, what it leaves unstated falls through to `base`.
    fn merged_over(&self, base: &Self) -> Self;
}

/// An element part: the sparse mirror of a concrete element type,
/// which it merges into per field.
pub(crate) trait ElementPartOf: MergeOver + Clone {
    /// The concrete element the part mirrors.
    type Base: Default + Clone;
    /// Merge `self` over `base` per field, then apply its clears.
    fn apply_to(&self, base: &mut Self::Base);
}

impl MergeOver for TextElement {
    fn merged_over(&self, base: &Self) -> Self {
        self.cascade(base)
    }
}

impl MergeOver for LineElement {
    fn merged_over(&self, base: &Self) -> Self {
        self.cascade(base)
    }
}

impl MergeOver for RectElement {
    fn merged_over(&self, base: &Self) -> Self {
        self.cascade(base)
    }
}

/// Merge a part slot over a theme slot per field: `Set` merges its
/// content into the slot's content, `Blank` hides, `Inherit` clears
/// the slot back to no-opinion.
pub(crate) fn apply_slot<P: ElementPartOf>(slot: &mut Element<P::Base>, part: &Element<P>) {
    match part {
        Element::Inherit => *slot = Element::Inherit,
        Element::Blank => *slot = Element::Blank,
        Element::Set(p) => {
            let mut base = slot.as_set().cloned().unwrap_or_default();
            p.apply_to(&mut base);
            *slot = Element::Set(base);
        }
    }
}

/// Merge a part slot over a theme slot inside a cascade container
/// (`PerChannel` / `Sided`): `Inherit` keeps the base slot — the
/// container's layers always materialize, so `Inherit` must read as
/// no-opinion here — and the other variants behave as [`apply_slot`].
pub(crate) fn merge_slot_keep<P: ElementPartOf>(slot: &mut Element<P::Base>, part: &Element<P>) {
    match part {
        Element::Inherit => {}
        Element::Blank => *slot = Element::Blank,
        Element::Set(p) => {
            let mut base = slot.as_set().cloned().unwrap_or_default();
            p.apply_to(&mut base);
            *slot = Element::Set(base);
        }
    }
}

/// Compose two part slots, `own` layered over `base`: set-over-set
/// merges content, anything `own` states outright wins, and an
/// unstated `own` keeps `base`.
pub(crate) fn compose_slot<P: ElementPartOf>(own: &Element<P>, base: &Element<P>) -> Element<P> {
    match (own, base) {
        (Element::Set(p), Element::Set(b)) => Element::Set(p.merged_over(b)),
        (Element::Inherit, Element::Set(_)) | (Element::Inherit, Element::Blank) => base.clone(),
        _ => own.clone(),
    }
}

/// Compose two optional part slots, `own` layered over `base`: an
/// unstated `own` keeps `base`, `Set`-over-`Set` merges content, and
/// anything else `own` states wins outright.
pub(crate) fn compose_opt_slot<P: ElementPartOf>(
    own: &Option<Element<P>>,
    base: &Option<Element<P>>,
) -> Option<Element<P>> {
    match (own, base) {
        (None, _) => base.clone(),
        (Some(Element::Set(p)), Some(Element::Set(b))) => Some(Element::Set(p.merged_over(b))),
        (Some(o), _) => Some(o.clone()),
    }
}

/// Compose two optional sparse parts, `own` over `base`: an unstated
/// `own` keeps `base`; stated-over-stated merges.
pub(crate) fn merge_part<P: Clone + MergeOver>(own: &Option<P>, base: &Option<P>) -> Option<P> {
    match (own, base) {
        (None, b) => b.clone(),
        (Some(o), Some(b)) => Some(o.merged_over(b)),
        (Some(o), None) => Some(o.clone()),
    }
}

/// Compose two optional margin overrides, `own` over `base`, per side.
pub(crate) fn merge_margin_part(
    own: &Option<MarginPart>,
    base: &Option<MarginPart>,
) -> Option<MarginPart> {
    match (own, base) {
        (None, b) => *b,
        (Some(o), Some(b)) => Some(o.cascade(b)),
        (Some(o), None) => Some(*o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::Margin;

    #[test]
    fn element_cascade_walks_inherit_to_parent() {
        let parent = TextElement::default();
        let leaf: Element<TextElement> = Element::Inherit;
        assert!(std::ptr::eq(leaf.cascade(Some(&parent)).unwrap(), &parent));
    }

    #[test]
    fn element_cascade_blank_shortcircuits_to_none() {
        let parent = TextElement::default();
        let leaf: Element<TextElement> = Element::Blank;
        assert!(leaf.cascade(Some(&parent)).is_none());
    }

    #[test]
    fn element_cascade_set_wins_over_parent() {
        let parent = TextElement::default();
        let mine = TextElement::default();
        let leaf: Element<TextElement> = Element::Set(mine.clone());
        let resolved = leaf.cascade(Some(&parent)).unwrap();
        // Set wins — the returned reference is to the leaf's value,
        // not the parent.
        assert!(!std::ptr::eq(resolved, &parent));
    }

    #[test]
    fn rotation_along_across_resolve_against_baseline() {
        // Cartesian Bottom axis baseline points east (0°): Along = 0°,
        // Across = 90°.
        assert_eq!(Rotation::Along.resolve(0.0), 0.0);
        assert_eq!(Rotation::Across.resolve(0.0), 90.0);
        // Cartesian Left axis baseline points north (90°): Along = 90°
        // (text reads up the axis), Across = 180°.
        assert_eq!(Rotation::Along.resolve(90.0), 90.0);
        assert_eq!(Rotation::Across.resolve(90.0), 180.0);
        // Polar angular tick at 45° follows tangent 45°: Along = 45°,
        // Across = 135° (radial-outward direction).
        assert_eq!(Rotation::Along.resolve(45.0), 45.0);
        assert_eq!(Rotation::Across.resolve(45.0), 135.0);
        // Absolute Degrees pass through regardless of baseline.
        assert_eq!(Rotation::Degrees(30.0).resolve(0.0), 30.0);
        assert_eq!(Rotation::Degrees(30.0).resolve(90.0), 30.0);
    }

    #[test]
    fn text_element_cascade_merges_outline_fields_independently() {
        let parent = TextElement {
            text_stroke: Some(ThemeColor::Ink),
            text_linewidth_pt: Some(Length::Abs(2.0)),
            ..TextElement::default()
        };

        // Child sets only the width: the parent's outline color survives.
        let child_width = TextElement {
            text_linewidth_pt: Some(Length::Abs(0.5)),
            ..TextElement::default()
        };
        let merged = child_width.cascade(&parent);
        assert_eq!(merged.text_stroke, Some(ThemeColor::Ink));
        assert_eq!(merged.text_linewidth_pt, Some(Length::Abs(0.5)));

        // Child sets only the color: the parent's width survives.
        let child_color = TextElement {
            text_stroke: Some(ThemeColor::Accent),
            ..TextElement::default()
        };
        let merged = child_color.cascade(&parent);
        assert_eq!(merged.text_stroke, Some(ThemeColor::Accent));
        assert_eq!(merged.text_linewidth_pt, Some(Length::Abs(2.0)));
    }

    #[test]
    fn margin_part_cascades_per_side() {
        let child = MarginPart {
            bottom: Some(Length::Abs(5.0)),
            ..MarginPart::default()
        };
        let parent = MarginPart::new(
            Length::Abs(1.0),
            Length::Abs(2.0),
            Length::Abs(3.0),
            Length::Abs(4.0),
        );
        // The child's set side wins; unset sides keep the parent's.
        assert_eq!(
            child.cascade(&parent).collapse(Margin::ZERO),
            Margin::new(
                Length::Abs(1.0),
                Length::Abs(2.0),
                Length::Abs(5.0),
                Length::Abs(4.0),
            )
        );

        // TextElement cascade merges margins per side, not wholesale.
        let parent_el = TextElement {
            margin: Some(parent),
            ..TextElement::default()
        };
        let child_el = TextElement {
            margin: Some(child),
            ..TextElement::default()
        };
        assert_eq!(
            child_el.cascade(&parent_el).margin,
            Some(child.cascade(&parent))
        );
    }

    #[test]
    fn rect_element_per_side_border_fields_fall_back_to_the_scalars() {
        use std::sync::Arc;
        let el = RectElement {
            color: Some(ThemeColor::Ink),
            linewidth_pt: Some(Length::Abs(1.0)),
            linetype: Some(Arc::from([])),
            border_widths_pt: Some([Some(Length::Abs(2.0)), None, None, None]),
            border_colors: Some([Some(ThemeColor::Accent), None, None, None]),
            border_linetypes: None,
            ..RectElement::default()
        };
        assert_eq!(el.side_widths_pt()[0], Some(Length::Abs(2.0)));
        assert_eq!(el.side_widths_pt()[1], Some(Length::Abs(1.0)));
        assert_eq!(el.side_colors()[0], Some(ThemeColor::Accent));
        assert_eq!(el.side_colors()[3], Some(ThemeColor::Ink));
        assert!(el.side_linetypes().iter().all(|l| l.is_some()));
    }

    #[test]
    fn rect_element_cascade_reanchors_per_side_fields_on_a_child_scalar() {
        // The parent zeroes a side and colors another; a child that sets
        // its own scalar color resolves its `None` sides against that
        // color, not against the parent's per-side colors — but a child
        // without a scalar inherits the parent's sides.
        let parent = RectElement {
            color: Some(ThemeColor::Ink),
            border_colors: Some([
                Some(ThemeColor::Accent),
                Some(ThemeColor::Paper),
                None,
                None,
            ]),
            ..RectElement::default()
        };
        let child_scalar = RectElement {
            color: Some(ThemeColor::Fixed(zygos::color::Color::WHITE)),
            border_colors: Some([None, Some(ThemeColor::Ink), None, None]),
            ..RectElement::default()
        };
        let merged = child_scalar.cascade(&parent);
        assert_eq!(
            merged.side_colors(),
            [
                Some(ThemeColor::Fixed(zygos::color::Color::WHITE)),
                Some(ThemeColor::Ink),
                Some(ThemeColor::Fixed(zygos::color::Color::WHITE)),
                Some(ThemeColor::Fixed(zygos::color::Color::WHITE)),
            ]
        );

        let child_quiet = RectElement {
            border_colors: Some([None, Some(ThemeColor::Ink), None, None]),
            ..RectElement::default()
        };
        let merged = child_quiet.cascade(&parent);
        assert_eq!(
            merged.side_colors(),
            [
                Some(ThemeColor::Accent),
                Some(ThemeColor::Ink),
                Some(ThemeColor::Ink),
                Some(ThemeColor::Ink),
            ]
        );

        // A child that sets only scalars, with no per-side arrays of its
        // own, re-anchors too: every side takes the child's scalar, none
        // the parent's per-side values.
        let white = ThemeColor::Fixed(zygos::color::Color::WHITE);
        let parent = RectElement {
            color: Some(ThemeColor::Ink),
            linewidth_pt: Some(Length::Abs(1.0)),
            linetype: Some(std::sync::Arc::from([])),
            style: Some(LineStyle::Single),
            border_colors: Some([Some(ThemeColor::Accent), None, None, None]),
            border_widths_pt: Some([Some(Length::Abs(0.0)), None, None, None]),
            border_linetypes: Some([Some(std::sync::Arc::from([])), None, None, None]),
            border_styles: Some([Some(LineStyle::Double), None, None, None]),
            ..RectElement::default()
        };
        let dashed: std::sync::Arc<[crate::style::LinetypeStep]> = std::sync::Arc::from([
            crate::style::LinetypeStep::Dash(4.0),
            crate::style::LinetypeStep::Gap(4.0),
        ]);
        let child_scalars = RectElement {
            color: Some(white.clone()),
            linewidth_pt: Some(Length::Abs(2.0)),
            linetype: Some(dashed.clone()),
            style: Some(LineStyle::Double),
            ..RectElement::default()
        };
        let merged = child_scalars.cascade(&parent);
        assert_eq!(
            merged.side_colors(),
            std::array::from_fn(|_| Some(white.clone()))
        );
        assert_eq!(merged.side_widths_pt(), [Some(Length::Abs(2.0)); 4]);
        assert_eq!(
            merged.side_linetypes(),
            std::array::from_fn(|_| Some(dashed.clone()))
        );
        assert_eq!(merged.side_styles(), [Some(LineStyle::Double); 4]);

        // A child setting neither scalars nor arrays keeps the parent's
        // per-side values.
        let merged = RectElement::default().cascade(&parent);
        assert_eq!(merged.border_colors, parent.border_colors);
        assert_eq!(merged.border_widths_pt, parent.border_widths_pt);
        assert_eq!(merged.border_linetypes, parent.border_linetypes);
        assert_eq!(merged.border_styles, parent.border_styles);
    }

    #[test]
    fn text_concrete_defaults_leaves_text_stroke_unset() {
        let d = text_concrete_defaults();
        // `None` is the terminal "fill only" value — a concrete color here
        // would outline every string in the figure.
        assert!(d.text_stroke.is_none());
        // The width, by contrast, has a concrete fallback so a resolved
        // outline color always has a pen to draw with.
        assert_eq!(d.text_linewidth_pt, Some(Length::Abs(DEFAULT_LINEWIDTH_PT)));
    }
}
