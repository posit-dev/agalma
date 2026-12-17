//! Measurements and the bottom-of-cascade constants they resolve
//! against.
//!
//! A [`Length`] is an absolute pt value, a multiplier against a
//! parent's resolved length, or a multiplier against a root element's
//! resolved value (a [`LengthAnchor`]). Mirrors ggplot2's `rel()`
//! affordance: a sub-element's `size_pt` can be `Rel(1.5)` to read as
//! "1.5× the inherited parent size" without recomputing absolute
//! values. Resolution is one step — `length.resolve(parent_pt,
//! anchors)`; walking the inheritance chain is the caller's job, and
//! [`LengthAnchors::DEFAULT`] stands in where no theme is in scope.
//!
//! [`Margin`] is the four-sided container over a length type, and
//! [`MarginPart`] its sparse per-side override. The `DEFAULT_*`
//! constants are the concrete parent values at the bottom of every
//! cascade.

/// Default text size, pt. Single source of truth shared by the text
/// concrete defaults (which wrap it in `Length::Abs`) and any chrome
/// site that needs the bottom-of-cascade parent value to resolve a
/// `Length::Rel`. Matches ggplot2's `base_size = 11`.
pub const DEFAULT_TEXT_SIZE_PT: f64 = 11.0;
/// Default text lineheight multiplier — applied as `Rel(_)` against
/// the resolved text size.
pub const DEFAULT_TEXT_LINEHEIGHT: f64 = 1.2;
/// Default line width, pt. Shared by the line concrete defaults and
/// any chrome site that needs the bottom-of-cascade parent value to
/// resolve a `Length::Rel`.
pub const DEFAULT_LINEWIDTH_PT: f64 = 1.0;

/// A root-element value an anchored [`Length`] resolves against.
/// Anchors give a measurement a fixed, nameable reference frame that
/// does not depend on which slot consumes it — the way CSS `rem`
/// reads the root font size regardless of nesting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LengthAnchor {
    /// The root text element's resolved size.
    TextSize,
    /// The root text element's resolved lineheight.
    TextLineheight,
    /// The root line element's resolved width.
    LineWidth,
}

impl LengthAnchor {
    /// The value this anchor takes with no theme in scope: the
    /// concrete bottom-of-cascade defaults.
    pub fn default_pt(self) -> f64 {
        match self {
            Self::TextSize => DEFAULT_TEXT_SIZE_PT,
            Self::TextLineheight => DEFAULT_TEXT_SIZE_PT * DEFAULT_TEXT_LINEHEIGHT,
            Self::LineWidth => DEFAULT_LINEWIDTH_PT,
        }
    }
}

/// The resolved root-element values that anchored [`Length`]s read.
/// Carried by value so resolution stays a pure function of the length
/// and its context.
///
/// The constructor that reads these values off a theme,
/// `LengthAnchors::from_theme`, is defined in `theme/root.rs`, beside
/// the [`Theme`](crate::theme::Theme) it reads.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LengthAnchors {
    /// Root text size, pt.
    pub text_size_pt: f64,
    /// Root text lineheight, pt.
    pub text_lineheight_pt: f64,
    /// Root linewidth, pt.
    pub line_width_pt: f64,
}

impl LengthAnchors {
    /// The concrete bottom-of-cascade values — what anchored lengths
    /// resolve against where no theme is in scope (the rich-text
    /// shaping path), and what an anchor referenced *inside* its own
    /// root element reads, so an anchor never depends on itself.
    pub const DEFAULT: Self = Self {
        text_size_pt: DEFAULT_TEXT_SIZE_PT,
        text_lineheight_pt: DEFAULT_TEXT_SIZE_PT * DEFAULT_TEXT_LINEHEIGHT,
        line_width_pt: DEFAULT_LINEWIDTH_PT,
    };

    /// The resolved value of one anchor.
    #[inline]
    pub fn get(&self, anchor: LengthAnchor) -> f64 {
        match anchor {
            LengthAnchor::TextSize => self.text_size_pt,
            LengthAnchor::TextLineheight => self.text_lineheight_pt,
            LengthAnchor::LineWidth => self.line_width_pt,
        }
    }
}

impl Default for LengthAnchors {
    /// [`Self::DEFAULT`] — the concrete bottom-of-cascade values.
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A measurement: absolute, relative to a parent, or anchored to a
/// root element's resolved value.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Length {
    /// Absolute size in pt.
    Abs(f64),
    /// Multiplier against the inherited parent's resolved length.
    /// `Rel(1.5)` on a child = 1.5× the parent's resolved pt value.
    Rel(f64),
    /// Multiplier against a root element's resolved value, read from
    /// the [`LengthAnchors`] in scope rather than from the parent —
    /// `Anchored(TextSize, 0.5)` is half the root text size wherever
    /// the length sits.
    Anchored(LengthAnchor, f64),
}

impl Length {
    /// Resolve against the parent's already-resolved pt value and the
    /// anchors in scope. `Abs` ignores both; `Rel(m)` returns
    /// `parent_pt * m`; `Anchored(a, m)` returns `anchors.get(a) * m`.
    #[inline]
    pub fn resolve(self, parent_pt: f64, anchors: LengthAnchors) -> f64 {
        match self {
            Length::Abs(v) => v,
            Length::Rel(m) => parent_pt * m,
            Length::Anchored(a, m) => anchors.get(a) * m,
        }
    }

    /// `true` if this is an absolute length.
    #[inline]
    pub fn is_abs(self) -> bool {
        matches!(self, Length::Abs(_))
    }
}

/// Ergonomic constructor: `pt(11.0)` reads as a concrete 11 pt size.
#[inline]
pub const fn pt(v: f64) -> Length {
    Length::Abs(v)
}

/// Ergonomic constructor: `rel(1.5)` reads as "1.5× the inherited
/// parent size".
#[inline]
pub const fn rel(v: f64) -> Length {
    Length::Rel(v)
}

impl Default for Length {
    /// `Rel(1.0)` — "same as the parent's resolved length". A safe
    /// default for sub-element fields that should inherit by default.
    fn default() -> Self {
        Length::Rel(1.0)
    }
}

/// Four-sided spacing, each side an independent length of type `L`.
///
/// The default instantiation, `Margin<Length>`, is the theme's margin:
/// it resolves against an outer parent measurement (typically the
/// element's `size_pt` for text margins, or a fixed pt for container
/// padding). Other length models reuse the container with their own
/// side type and resolution rules.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Margin<L = Length> {
    /// Top edge length.
    pub top: L,
    /// Right edge length.
    pub right: L,
    /// Bottom edge length.
    pub bottom: L,
    /// Left edge length.
    pub left: L,
}

impl<L: Copy> Margin<L> {
    /// Construct a margin with all four sides set to `v`.
    #[inline]
    pub const fn all(v: L) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    /// Construct a margin with explicit per-side values, in `top,
    /// right, bottom, left` order.
    #[inline]
    pub const fn new(top: L, right: L, bottom: L, left: L) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

impl Margin<Length> {
    /// Resolve every side against `parent_pt` and the anchors in
    /// scope, returning a fully concretized `(top, right, bottom,
    /// left)` tuple in pt.
    #[inline]
    pub fn resolve(&self, parent_pt: f64, anchors: LengthAnchors) -> (f64, f64, f64, f64) {
        (
            self.top.resolve(parent_pt, anchors),
            self.right.resolve(parent_pt, anchors),
            self.bottom.resolve(parent_pt, anchors),
            self.left.resolve(parent_pt, anchors),
        )
    }

    /// A zero-length margin on every side.
    pub const ZERO: Self = Self::all(Length::Abs(0.0));
}

impl Default for Margin<Length> {
    /// Zero on every side.
    fn default() -> Self {
        Self::ZERO
    }
}

/// Sparse per-side override for a [`Margin`]: a `Some` side overrides,
/// a `None` side inherits the base margin's side. Sparse theme layers
/// (`TextElement::margin`, `ThemePart::margin`, table padding
/// overrides) carry this type so overriding one side never restates
/// the other three — the same per-side granularity
/// `RectElement::border_widths_pt` gives borders.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MarginPart {
    /// Top edge override.
    pub top: Option<Length>,
    /// Right edge override.
    pub right: Option<Length>,
    /// Bottom edge override.
    pub bottom: Option<Length>,
    /// Left edge override.
    pub left: Option<Length>,
}

impl MarginPart {
    /// Construct with all four sides overridden to `v`.
    #[inline]
    pub const fn all(v: Length) -> Self {
        Self {
            top: Some(v),
            right: Some(v),
            bottom: Some(v),
            left: Some(v),
        }
    }

    /// Construct with explicit per-side overrides.
    #[inline]
    pub const fn new(top: Length, right: Length, bottom: Length, left: Length) -> Self {
        Self {
            top: Some(top),
            right: Some(right),
            bottom: Some(bottom),
            left: Some(left),
        }
    }

    /// Merge `self` over `parent`: a set side wins, an unset side
    /// keeps the parent's override.
    pub fn cascade(&self, parent: &Self) -> Self {
        Self {
            top: self.top.or(parent.top),
            right: self.right.or(parent.right),
            bottom: self.bottom.or(parent.bottom),
            left: self.left.or(parent.left),
        }
    }

    /// Fill every unset side from `base`, producing a concrete margin.
    pub fn collapse(&self, base: Margin) -> Margin {
        Margin {
            top: self.top.unwrap_or(base.top),
            right: self.right.unwrap_or(base.right),
            bottom: self.bottom.unwrap_or(base.bottom),
            left: self.left.unwrap_or(base.left),
        }
    }

    /// Resolve every side against `parent_pt`, returning a fully
    /// concretized `(top, right, bottom, left)` tuple in pt. An unset
    /// side resolves to zero — a fully cascaded part has every side
    /// pinned by the concrete defaults, so zero is a defensive
    /// fallback for hand-built parts only.
    #[inline]
    pub fn resolve(&self, parent_pt: f64, anchors: LengthAnchors) -> (f64, f64, f64, f64) {
        let side = |s: Option<Length>| s.unwrap_or(Length::Abs(0.0)).resolve(parent_pt, anchors);
        (
            side(self.top),
            side(self.right),
            side(self.bottom),
            side(self.left),
        )
    }

    /// `true` when no side is overridden.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.top.is_none() && self.right.is_none() && self.bottom.is_none() && self.left.is_none()
    }

    /// Every side overridden to zero.
    pub const ZERO: MarginPart = MarginPart::all(Length::Abs(0.0));
}

impl From<Margin> for MarginPart {
    /// A part overriding all four sides to the margin's values.
    fn from(m: Margin) -> Self {
        Self::new(m.top, m.right, m.bottom, m.left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_resolve_handles_abs_and_rel() {
        let d = LengthAnchors::DEFAULT;
        assert_eq!(Length::Abs(8.0).resolve(11.0, d), 8.0);
        assert_eq!(Length::Rel(1.5).resolve(11.0, d), 16.5);
        assert_eq!(Length::Rel(0.5).resolve(20.0, d), 10.0);
        // Anchored lengths read the anchors, not the parent.
        assert_eq!(
            Length::Anchored(LengthAnchor::TextSize, 0.5).resolve(99.0, d),
            5.5
        );
        let custom = LengthAnchors {
            text_size_pt: 20.0,
            ..d
        };
        assert_eq!(
            Length::Anchored(LengthAnchor::TextSize, 0.5).resolve(99.0, custom),
            10.0
        );
    }
}
