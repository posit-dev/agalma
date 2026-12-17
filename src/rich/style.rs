//! Style deltas and the resolved style they cascade into.
//!
//! A [`StyleDelta`] is a sparse overlay: every field is `Option<...>`,
//! and `None` means "inherit". Deltas are what a style sheet stores and
//! what a `{selector body}` span contributes.
//!
//! A [`ResolvedStyle`] is the concrete result of applying a chain of
//! deltas — every length already in points, every flag decided. The
//! reducer carries one per inline run and per block, so the shaping
//! pass never has to resolve a length itself.
//!
//! [`ResolvedStyle::apply`] is the cascade step. It resolves `size`
//! first, then every other field against that new own size, and honours
//! [`StyleDelta::skip_inherit`] by reading the grandparent for the
//! named fields.

use std::sync::Arc;

use super::length::{FieldSet, LengthSpec, LineHeightSpec, RichMargin, StyleField};
use crate::filter::Filter;
use crate::font::{FontFeature, FontStyle};
use crate::palette::ThemeColor;
use crate::style::HAlign;
use crate::style::LinetypeStep;
use crate::text::TextStyle;

// ─── Direction ──────────────────────────────────────────────────────────────

/// Block-axis writing direction.
///
/// `text_direction` is a **block-axis** property: it flips which
/// physical side counts as "start" for our own block-level primitives
/// (bullet placement, indent / hanging application, `HAlign::Start` /
/// `End` resolution, blockquote's start-side bar, and the l / r swap
/// on any block-level [`RichMargin`]). It does **not** touch the
/// shaper's behavior — glyph order within a line is determined entirely by the
/// text's actual script content via the shaper's bidi resolution.
///
/// `Auto` (the default when the field is `None`) reads the direction
/// back from the shaping layer's bidi resolution after
/// shaping — for a block containing Arabic that resolves to `Rtl`, for
/// Latin to `Ltr`. Explicit `Ltr` / `Rtl` override our block-axis
/// interpretation even when the shaper infers the opposite; the source
/// text still shapes exactly as it would under `Auto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Direction {
    /// Read the direction from the shaper's bidi resolution of the block's
    /// text. Default.
    Auto,
    /// Left-to-right block-axis. Physical left = start.
    Ltr,
    /// Right-to-left block-axis. Physical right = start.
    Rtl,
}

// ─── StyleDelta ──────────────────────────────────────────────────────────────

/// Sparse overlay on a parent style. Every field is `Option<>` and
/// composes by overlay — `child`'s `Some` wins, `None` falls through
/// to the parent. Vector-valued fields (`features`) merge additively
/// by tag; a child entry with the same tag as a parent's replaces it.
///
/// Deltas cover both glyph-level styling (family / weight / italic /
/// … / colour / baseline shift) and block-level box properties
/// (margins, padding, backgrounds, borders, indent, bullets). Block
/// fields are ignored on inline spans and honoured on block-level
/// selectors (`paragraph`, `list_item`, `block_quote`, `h1`..`h6`,
/// `code_block`).
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
// Every field is optional in hand-written markup too: a delta states
// only what it changes.
#[cfg_attr(feature = "serde", serde(default))]
pub struct StyleDelta {
    // ── Glyph-level ──
    /// Font family. Overrides `families` from the base style entirely.
    pub family: Option<String>,
    /// CSS-style font weight (100..=900).
    pub weight: Option<u16>,
    /// Italic on/off.
    pub italic: Option<bool>,
    /// CSS `font-width` ratio (1.0 = normal, 0.5 = ultra-condensed).
    pub width: Option<f32>,
    /// Font size. `Relative(m)` compounds with the parent's size;
    /// `Em(m)` is the same thing (an element's size relative to its
    /// own size); `Rem(m)` reads against the run's base size.
    pub size: Option<LengthSpec>,
    /// Text colour. Resolved through the theme palette at draw time.
    pub color: Option<ThemeColor>,
    /// Letter spacing (tracking) in 1/1000 em (a relative unit), so a
    /// value survives a font-size change unchanged.
    pub tracking: Option<f32>,
    /// Underline decoration.
    pub underline: Option<bool>,
    /// Strikethrough decoration.
    pub strikethrough: Option<bool>,
    /// Baseline shift (positive = up). Applied as a per-glyph-run
    /// y-offset at draw time, since shaping does not model it.
    /// Nested shifts compound.
    pub baseline: Option<LengthSpec>,
    /// Per-glyph outline colour applied to this span. Emitted as a
    /// stroke-only glyph pass BEHIND the fill pass, mirroring the
    /// `text_stroke` field on chrome theme text elements.
    pub text_stroke: Option<ThemeColor>,
    /// Outline stroke width for [`Self::text_stroke`]. No effect
    /// unless `text_stroke` resolves to a colour.
    pub text_stroke_width: Option<LengthSpec>,
    /// OpenType feature settings applied to this span (e.g. small
    /// caps, tabular numerals, stylistic sets). `None` inherits from
    /// the parent; `Some(vec)` merges tag-by-tag onto the parent (a
    /// child entry with the same tag replaces the parent's, others
    /// carry through). An empty `Some(vec![])` explicitly clears the
    /// parent's features.
    pub features: Option<Vec<FontFeature>>,

    // ── Block-level ──
    /// Line height.
    pub lineheight: Option<LineHeightSpec>,
    /// Horizontal alignment within the block's width.
    pub align: Option<HAlign>,
    /// Block-axis writing direction. `None` inherits (falling through
    /// to the ancestor chain, then to [`Direction::Auto`] at the root
    /// — the shaper's inferred direction).
    pub text_direction: Option<Direction>,
    /// First-line indent.
    pub indent: Option<LengthSpec>,
    /// Continuation-line indent — hanging indent for lists.
    pub hanging: Option<LengthSpec>,
    /// Trbl margin (outside the box).
    pub margin: Option<RichMargin>,
    /// Trbl padding (inside the box, before content).
    pub padding: Option<RichMargin>,
    /// Block background colour.
    pub background: Option<ThemeColor>,
    /// Block border colour.
    pub border_color: Option<ThemeColor>,
    /// Block border thickness per side (top / right / bottom / left).
    /// Set one side to a non-zero value and the rest to zero for a
    /// single-edge bar (e.g. a blockquote's left rule). Setting all
    /// four to the same value draws a uniform rectangle border, which
    /// combines cleanly with `border_radius`. Mixed per-side widths
    /// draw four independent segments with square corners (mixing
    /// per-side widths with `border_radius` yields undefined visuals —
    /// the four segments still emit but the radius is ignored on the
    /// mixed path).
    pub border_width: Option<RichMargin>,
    /// Block border corner radius.
    pub border_radius: Option<LengthSpec>,
    /// Block border dash pattern. `None` inherits (which resolves to
    /// a solid stroke). Uses the crate-wide [`LinetypeStep`]
    /// representation — dash / gap lengths in pt. Marker steps aren't
    /// drawn on block borders (they're stripped to `Gap`); use them
    /// only when your linetype is shared with a line-geom channel and
    /// needs to survive both contexts.
    pub border_type: Option<Arc<[LinetypeStep]>>,
    /// Per-nesting-depth bullet markers for list items. `None`
    /// inherits; `Some(vec![])` suppresses the bullet at every depth;
    /// entries index by the list's 0-based nesting depth and cycle
    /// when the depth exceeds the vector length (so a 3-entry vector
    /// serves any nesting). An individual empty-string entry
    /// suppresses the marker at that specific depth.
    pub bullet: Option<Vec<String>>,
    /// Filter effect applied to what the selector paints (see
    /// [`crate::filter`]). On a block, the block's drawn box —
    /// background, border and text together; a drop shadow under a
    /// `code_block` or callout is the canonical use. On an inline
    /// span, the span's own glyph runs — a `.censored` class blurring
    /// its content. Span filters ask more of the renderer (isolating
    /// a run into its own layer), so a consumer may honor block
    /// filters first and degrade span ones with a warning. `None`
    /// renders unfiltered.
    pub filter: Option<Filter>,

    /// Fields that inherit from the **grandparent** rather than the
    /// parent. Skip-inheritance: `sup { size: relative(0.5),
    /// skip_inherit: [Size] }` keeps a doubly-nested superscript from
    /// shrinking to a quarter.
    pub skip_inherit: FieldSet,
}

impl StyleDelta {
    /// Empty (identity) delta — every field `None`, changes nothing.
    #[inline]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Overlay `over` on `self`. `over`'s `Some` fields win; `None`
    /// falls through to `self`.
    pub fn overlay(&self, over: &StyleDelta) -> StyleDelta {
        StyleDelta {
            family: over.family.clone().or_else(|| self.family.clone()),
            weight: over.weight.or(self.weight),
            italic: over.italic.or(self.italic),
            width: over.width.or(self.width),
            size: over.size.or(self.size),
            color: over.color.clone().or_else(|| self.color.clone()),
            tracking: over.tracking.or(self.tracking),
            underline: over.underline.or(self.underline),
            strikethrough: over.strikethrough.or(self.strikethrough),
            baseline: over.baseline.or(self.baseline),
            text_stroke: over
                .text_stroke
                .clone()
                .or_else(|| self.text_stroke.clone()),
            text_stroke_width: over.text_stroke_width.or(self.text_stroke_width),
            features: merge_features(self.features.as_deref(), over.features.as_deref()),
            lineheight: over.lineheight.or(self.lineheight),
            align: over.align.or(self.align),
            text_direction: over.text_direction.or(self.text_direction),
            indent: over.indent.or(self.indent),
            hanging: over.hanging.or(self.hanging),
            margin: over.margin.or(self.margin),
            padding: over.padding.or(self.padding),
            background: over.background.clone().or_else(|| self.background.clone()),
            border_color: over
                .border_color
                .clone()
                .or_else(|| self.border_color.clone()),
            border_width: over.border_width.or(self.border_width),
            border_radius: over.border_radius.or(self.border_radius),
            border_type: over
                .border_type
                .clone()
                .or_else(|| self.border_type.clone()),
            bullet: over.bullet.clone().or_else(|| self.bullet.clone()),
            filter: over.filter.clone().or_else(|| self.filter.clone()),
            skip_inherit: self.skip_inherit.union(over.skip_inherit),
        }
    }
}

/// Overlay `over` onto `parent` with tag-level merge semantics: the
/// child replaces same-tag entries from the parent and appends new
/// tags; `None` on either side falls through / passes the other. An
/// explicit empty `Some(vec![])` on the child clears the parent's
/// features.
fn merge_features(
    parent: Option<&[FontFeature]>,
    over: Option<&[FontFeature]>,
) -> Option<Vec<FontFeature>> {
    match (parent, over) {
        (None, None) => None,
        (Some(p), None) => Some(p.to_vec()),
        (None, Some(o)) => Some(o.to_vec()),
        (Some(p), Some(o)) => {
            let mut out: Vec<FontFeature> = p
                .iter()
                .filter(|f| !o.iter().any(|c| c.tag == f.tag))
                .copied()
                .collect();
            out.extend_from_slice(o);
            Some(out)
        }
    }
}

// ─── ResolvedStyle ──────────────────────────────────────────────────────────

/// A style with every length already in points and every flag decided.
/// One of these rides on each inline run and each block the reducer
/// emits, so the shaping pass reads concrete numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStyle {
    // ── Glyph-level ──
    /// Font family override. `None` keeps the base style's chain.
    pub family: Option<String>,
    /// CSS-style font weight.
    pub weight: u16,
    /// Italic flag.
    pub italic: bool,
    /// CSS `font-width` ratio.
    pub width: f32,
    /// Font size in points.
    pub size_pt: f64,
    /// Text colour, still palette-relative until draw time.
    pub color: Option<ThemeColor>,
    /// Letter spacing in 1/1000 em.
    pub tracking: f32,
    /// Underline flag.
    pub underline: bool,
    /// Strikethrough flag.
    pub strikethrough: bool,
    /// Accumulated baseline shift in points (positive = up).
    pub baseline_pt: f64,
    /// Glyph outline colour. `None` = fill only.
    pub text_stroke: Option<ThemeColor>,
    /// Glyph outline width in points.
    pub text_stroke_width_pt: f64,
    /// OpenType features in effect.
    pub features: Vec<FontFeature>,

    // ── Block-level ──
    /// Line height.
    pub lineheight: LineHeightSpec,
    /// Horizontal alignment, `None` = defer to the caller.
    pub align: Option<HAlign>,
    /// Block-axis direction, `None` = read back from the shaper.
    pub text_direction: Option<Direction>,
    /// First-line indent in points.
    pub indent_pt: f64,
    /// Continuation-line indent in points.
    pub hanging_pt: f64,
    /// Outer spacing in points, `[top, right, bottom, left]`.
    pub margin_pt: [f64; 4],
    /// Inner spacing in points, `[top, right, bottom, left]`.
    pub padding_pt: [f64; 4],
    /// Block background colour.
    pub background: Option<ThemeColor>,
    /// Block border colour.
    pub border_color: Option<ThemeColor>,
    /// Block border widths in points, `[top, right, bottom, left]`.
    pub border_width_pt: [f64; 4],
    /// Block border corner radius in points.
    pub border_radius_pt: f64,
    /// Block border dash pattern.
    pub border_type: Option<Arc<[LinetypeStep]>>,
    /// Per-nesting-depth bullet markers.
    pub bullet: Option<Vec<String>>,
    /// Filter effect on the block's box or the span's runs; `None`
    /// renders unfiltered. Stripped by [`Self::for_inline`], so a
    /// block's filter never re-applies to its own content.
    pub filter: Option<Filter>,
}

impl ResolvedStyle {
    /// The root of the cascade: everything the base [`TextStyle`]
    /// dictates, with no box spacing and no decorations.
    pub fn from_base(base: &TextStyle) -> Self {
        Self {
            family: None,
            weight: base.weight,
            italic: matches!(base.style, FontStyle::Italic),
            width: base.width,
            size_pt: base.size_pt as f64,
            color: None,
            tracking: base.tracking,
            underline: base.underline,
            strikethrough: base.strikethrough,
            baseline_pt: 0.0,
            text_stroke: None,
            text_stroke_width_pt: 0.0,
            features: base.features.clone(),
            lineheight: match base.line_height {
                crate::text::LineHeight::Mult(m) => LineHeightSpec::Mult(m as f64),
                crate::text::LineHeight::Absolute(v) => LineHeightSpec::Pt(v as f64),
            },
            align: None,
            text_direction: None,
            indent_pt: 0.0,
            hanging_pt: 0.0,
            margin_pt: [0.0; 4],
            padding_pt: [0.0; 4],
            background: None,
            border_color: None,
            border_width_pt: [0.0; 4],
            border_radius_pt: 0.0,
            border_type: None,
            bullet: None,
            filter: None,
        }
    }

    /// Apply `delta` on top of `self`, producing the child's resolved
    /// style.
    ///
    /// `grandparent` supplies the inherited value for any field named
    /// in `delta.skip_inherit`; `base_size_pt` anchors `Rem`. `size`
    /// resolves first so every other `Em` length measures against the
    /// child's own size rather than the parent's.
    pub fn apply(
        &self,
        delta: &StyleDelta,
        grandparent: &ResolvedStyle,
        base_size_pt: f64,
    ) -> ResolvedStyle {
        let src = |field: StyleField| -> &ResolvedStyle {
            if delta.skip_inherit.contains(field) {
                grandparent
            } else {
                self
            }
        };

        let parent_size = src(StyleField::Size).size_pt;
        // `Em` on `size` is degenerate — an element's size relative to
        // its own size — so it reads the same as `Relative`.
        let size_pt = delta
            .size
            .map(|s| s.resolve(parent_size, parent_size, base_size_pt))
            .unwrap_or(parent_size);
        let len = |spec: Option<LengthSpec>, parent: f64| -> f64 {
            spec.map(|s| s.resolve(parent, size_pt, base_size_pt))
                .unwrap_or(parent)
        };
        let sides = |spec: Option<RichMargin>, parent: [f64; 4]| -> [f64; 4] {
            spec.map(|m| m.resolve(parent, size_pt, base_size_pt))
                .unwrap_or(parent)
        };

        ResolvedStyle {
            family: delta
                .family
                .clone()
                .or_else(|| src(StyleField::Family).family.clone()),
            weight: delta.weight.unwrap_or(src(StyleField::Weight).weight),
            italic: delta.italic.unwrap_or(src(StyleField::Italic).italic),
            width: delta.width.unwrap_or(src(StyleField::Width).width),
            size_pt,
            color: delta
                .color
                .clone()
                .or_else(|| src(StyleField::Color).color.clone()),
            tracking: delta.tracking.unwrap_or(src(StyleField::Tracking).tracking),
            underline: delta
                .underline
                .unwrap_or(src(StyleField::Underline).underline),
            strikethrough: delta
                .strikethrough
                .unwrap_or(src(StyleField::Strikethrough).strikethrough),
            // Baseline shift is cumulative: a `sup` inside a `sup`
            // lifts twice.
            baseline_pt: {
                let inherited = src(StyleField::Baseline).baseline_pt;
                match delta.baseline {
                    Some(s) => inherited + s.resolve(inherited, size_pt, base_size_pt),
                    None => inherited,
                }
            },
            text_stroke: delta
                .text_stroke
                .clone()
                .or_else(|| src(StyleField::TextStroke).text_stroke.clone()),
            text_stroke_width_pt: len(
                delta.text_stroke_width,
                src(StyleField::TextStrokeWidth).text_stroke_width_pt,
            ),
            features: merge_features(
                Some(&src(StyleField::Family).features),
                delta.features.as_deref(),
            )
            .unwrap_or_default(),
            lineheight: delta
                .lineheight
                .map(|lh| lh.resolve(src(StyleField::LineHeight).lineheight))
                .unwrap_or(src(StyleField::LineHeight).lineheight),
            align: delta.align.or(src(StyleField::Align).align),
            text_direction: delta.text_direction.or(self.text_direction),
            indent_pt: len(delta.indent, src(StyleField::Indent).indent_pt),
            hanging_pt: len(delta.hanging, src(StyleField::Hanging).hanging_pt),
            margin_pt: sides(delta.margin, src(StyleField::Margin).margin_pt),
            padding_pt: sides(delta.padding, src(StyleField::Padding).padding_pt),
            background: delta
                .background
                .clone()
                .or_else(|| src(StyleField::Background).background.clone()),
            border_color: delta
                .border_color
                .clone()
                .or_else(|| src(StyleField::BorderColor).border_color.clone()),
            border_width_pt: sides(
                delta.border_width,
                src(StyleField::BorderWidth).border_width_pt,
            ),
            border_radius_pt: len(
                delta.border_radius,
                src(StyleField::BorderRadius).border_radius_pt,
            ),
            border_type: delta
                .border_type
                .clone()
                .or_else(|| self.border_type.clone()),
            bullet: delta
                .bullet
                .clone()
                .or_else(|| src(StyleField::Bullet).bullet.clone()),
            filter: delta.filter.clone().or_else(|| self.filter.clone()),
        }
    }

    /// Copy with every box-level field reset.
    ///
    /// Used when a block's resolved style seeds the inline cascade for
    /// its own content: the block already draws its background, border
    /// and spacing itself, so a descendant span must not inherit them
    /// and paint a second chip. The classic default sheet reaches the same
    /// result by carrying explicit resets on every inline tag.
    pub fn for_inline(&self) -> ResolvedStyle {
        ResolvedStyle {
            align: None,
            indent_pt: 0.0,
            hanging_pt: 0.0,
            margin_pt: [0.0; 4],
            padding_pt: [0.0; 4],
            background: None,
            border_color: None,
            border_width_pt: [0.0; 4],
            border_radius_pt: 0.0,
            border_type: None,
            bullet: None,
            filter: None,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::length::{em, pt, relative, rem};
    use crate::text::TextStyle;

    fn base() -> ResolvedStyle {
        ResolvedStyle::from_base(&TextStyle::new(10.0))
    }

    #[test]
    fn overlay_prefers_child_some_over_parent_some() {
        let parent = StyleDelta {
            weight: Some(400),
            italic: Some(false),
            ..StyleDelta::empty()
        };
        let child = StyleDelta {
            weight: Some(700),
            ..StyleDelta::empty()
        };
        let merged = parent.overlay(&child);
        assert_eq!(merged.weight, Some(700), "child weight wins");
        assert_eq!(merged.italic, Some(false), "parent italic falls through");
    }

    #[test]
    fn overlay_prefers_child_text_direction_over_parent() {
        let parent = StyleDelta {
            text_direction: Some(Direction::Ltr),
            ..StyleDelta::empty()
        };
        let child = StyleDelta {
            text_direction: Some(Direction::Rtl),
            ..StyleDelta::empty()
        };
        assert_eq!(
            parent.overlay(&child).text_direction,
            Some(Direction::Rtl),
            "child text_direction wins"
        );
        assert_eq!(
            parent.overlay(&StyleDelta::empty()).text_direction,
            Some(Direction::Ltr),
            "None on child falls through to parent"
        );
    }

    #[test]
    fn overlay_merges_features_by_tag() {
        let parent = StyleDelta {
            features: Some(vec![
                FontFeature {
                    tag: *b"liga",
                    value: 1,
                },
                FontFeature {
                    tag: *b"kern",
                    value: 1,
                },
            ]),
            ..StyleDelta::empty()
        };
        let child = StyleDelta {
            features: Some(vec![
                FontFeature {
                    tag: *b"liga",
                    value: 0,
                },
                FontFeature {
                    tag: *b"smcp",
                    value: 1,
                },
            ]),
            ..StyleDelta::empty()
        };
        let merged = parent.overlay(&child).features.unwrap();
        // kern from parent (child didn't touch), liga replaced by
        // child (0), smcp added by child.
        assert!(merged.contains(&FontFeature {
            tag: *b"kern",
            value: 1
        }));
        assert!(merged.contains(&FontFeature {
            tag: *b"liga",
            value: 0
        }));
        assert!(merged.contains(&FontFeature {
            tag: *b"smcp",
            value: 1
        }));
        assert_eq!(merged.len(), 3);
    }

    #[test]
    fn filter_overlays_and_is_block_scoped() {
        use crate::length::pt;
        let shadow = Filter::drop_shadow(pt(2.0), pt(3.0), pt(1.5), ThemeColor::Ink);
        let parent = StyleDelta {
            filter: Some(shadow.clone()),
            ..StyleDelta::empty()
        };
        // Overlay: the child inherits; its own filter wins when set.
        assert_eq!(
            parent.overlay(&StyleDelta::empty()).filter,
            Some(shadow.clone())
        );
        let child = StyleDelta {
            filter: Some(Filter::blur(pt(1.0))),
            ..StyleDelta::empty()
        };
        assert_eq!(parent.overlay(&child).filter, Some(Filter::blur(pt(1.0))));
        // Apply carries it to the resolved style, and `for_inline`
        // strips it — a span must not filter its block's box twice.
        let base = base();
        let resolved = base.apply(&parent, &base, 10.0);
        assert_eq!(resolved.filter, Some(shadow));
        assert_eq!(resolved.for_inline().filter, None);
    }

    #[test]
    fn overlay_none_child_falls_through() {
        let parent = StyleDelta {
            color: Some(ThemeColor::Ink),
            ..StyleDelta::empty()
        };
        let merged = parent.overlay(&StyleDelta::empty());
        assert_eq!(merged.color, Some(ThemeColor::Ink));
    }

    #[test]
    fn relative_sizes_compound_through_nesting() {
        let b = base();
        let half = StyleDelta {
            size: Some(relative(0.5)),
            ..StyleDelta::empty()
        };
        let one = b.apply(&half, &b, 10.0);
        let two = one.apply(&half, &b, 10.0);
        assert!((one.size_pt - 5.0).abs() < 1e-9);
        assert!((two.size_pt - 2.5).abs() < 1e-9, "got {}", two.size_pt);
    }

    #[test]
    fn em_on_size_reads_the_same_as_relative() {
        let b = base();
        let by_em = b.apply(
            &StyleDelta {
                size: Some(em(0.5)),
                ..StyleDelta::empty()
            },
            &b,
            10.0,
        );
        let by_rel = b.apply(
            &StyleDelta {
                size: Some(relative(0.5)),
                ..StyleDelta::empty()
            },
            &b,
            10.0,
        );
        assert_eq!(by_em.size_pt, by_rel.size_pt);
    }

    #[test]
    fn em_spacing_measures_against_the_elements_own_size() {
        let b = base();
        let h = b.apply(
            &StyleDelta {
                size: Some(relative(2.0)),
                margin: Some(RichMargin::new(em(1.0), pt(0.0), pt(0.0), pt(0.0))),
                ..StyleDelta::empty()
            },
            &b,
            10.0,
        );
        // 2 × 10pt size, so `em(1)` of top margin is 20pt — not the
        // 10pt a base-anchored reading would give.
        assert!(
            (h.margin_pt[0] - 20.0).abs() < 1e-9,
            "got {:?}",
            h.margin_pt
        );
    }

    #[test]
    fn rem_ignores_nesting_depth() {
        let b = base();
        let shrink = StyleDelta {
            size: Some(relative(0.5)),
            indent: Some(rem(1.0)),
            ..StyleDelta::empty()
        };
        let deep = b.apply(&shrink, &b, 10.0).apply(&shrink, &b, 10.0);
        assert!((deep.indent_pt - 10.0).abs() < 1e-9);
    }

    #[test]
    fn skip_inherit_reads_the_grandparent() {
        let b = base();
        let sup = StyleDelta {
            size: Some(relative(0.5)),
            skip_inherit: FieldSet::of(&[StyleField::Size]),
            ..StyleDelta::empty()
        };
        let one = b.apply(&sup, &b, 10.0);
        // The nested sup's parent is `one`, its grandparent `b`; the
        // skip makes it read `b`, so it stays at half the base size.
        let two = one.apply(&sup, &b, 10.0);
        assert!((one.size_pt - 5.0).abs() < 1e-9);
        assert!((two.size_pt - 5.0).abs() < 1e-9, "got {}", two.size_pt);
    }

    #[test]
    fn baseline_shifts_accumulate_through_nesting() {
        let b = base();
        let sup = StyleDelta {
            baseline: Some(em(1.0)),
            ..StyleDelta::empty()
        };
        let one = b.apply(&sup, &b, 10.0);
        let two = one.apply(&sup, &b, 10.0);
        assert!((one.baseline_pt - 10.0).abs() < 1e-9);
        assert!((two.baseline_pt - 20.0).abs() < 1e-9);
    }

    #[test]
    fn for_inline_clears_box_fields_but_keeps_glyph_fields() {
        let b = base();
        let block = b.apply(
            &StyleDelta {
                weight: Some(700),
                background: Some(ThemeColor::Accent),
                padding: Some(RichMargin::all(pt(4.0))),
                bullet: Some(vec!["•".to_string()]),
                ..StyleDelta::empty()
            },
            &b,
            10.0,
        );
        let inline = block.for_inline();
        assert_eq!(inline.weight, 700, "glyph fields survive");
        assert!(inline.background.is_none());
        assert_eq!(inline.padding_pt, [0.0; 4]);
        assert!(inline.bullet.is_none());
    }
}
