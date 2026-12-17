//! Default value sequences for scales: the values a scale falls back
//! to when the plot doesn't supply explicit ones. Plain data — this
//! crate cannot name a scale — so each kind carries its sequences and
//! the consumer decides how a missing default reads (its own ramps,
//! an error, …).
//!
//! Every kind splits by scale type: `discrete` (indexed by category)
//! and `continuous` (interpolated or indexed across the data range,
//! at the consumer's discretion). The split is uniform across kinds
//! even where one side has no mainstream analogue, so the format, the
//! merge mechanics and the docs stay regular.

use std::sync::Arc;

use crate::palette::ThemeColor;
use crate::style::LinetypeStep;

/// Apply a tri-state sequence override onto a concrete slot: `None`
/// leaves it, `Some(None)` clears it to no-opinion, `Some(Some(_))`
/// replaces the sequence wholesale.
fn apply_seq<T: Clone>(slot: &mut Option<Vec<T>>, part: &Option<Option<Vec<T>>>) {
    if let Some(part) = part {
        *slot = part.clone();
    }
}

/// Compose two tri-state sequence overrides, `own` over `base`.
fn merge_seq<T: Clone>(
    own: &Option<Option<Vec<T>>>,
    base: &Option<Option<Vec<T>>>,
) -> Option<Option<Vec<T>>> {
    own.clone().or_else(|| base.clone())
}

macro_rules! scale_defaults {
    (
        $(#[$meta:meta])*
        $concrete:ident, $part:ident {
            $(
                $(#[doc = $doc:literal])*
                $field:ident : $ty:ty
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Default)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        pub struct $concrete {
            $(
                $(#[doc = $doc])*
                pub $field: Option<Vec<$ty>>,
            )*
        }

        impl $concrete {
            /// True when no sequence is set.
            pub fn is_empty(&self) -> bool {
                true $(&& self.$field.is_none())*
            }
        }

        /// Sparse mirror, with tri-state fields: `None` keeps the
        /// base, `Some(None)` clears back to no-opinion,
        /// `Some(Some(_))` replaces the sequence wholesale.
        #[derive(Debug, Clone, Default, PartialEq)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        pub struct $part {
            $(
                $(#[doc = $doc])*
                pub $field: Option<Option<Vec<$ty>>>,
            )*
        }

        impl $part {
            /// Apply this override in place: set fields win, unset
            /// fields leave the concrete value untouched.
            pub fn apply_to(&self, concrete: &mut $concrete) {
                $(apply_seq(&mut concrete.$field, &self.$field);)*
            }

            /// The part that means "`self` layered over `base`".
            pub fn merged_over(&self, base: &Self) -> Self {
                Self {
                    $($field: merge_seq(&self.$field, &base.$field),)*
                }
            }
        }
    };
}

scale_defaults!(
    /// Default color sequences for the color and fill scales.
    /// `ThemeColor` (not a concrete `Color`) so entries can be
    /// palette-relative — `Accent`, named entries, mixes — and
    /// `Theme::invert()` keeps working.
    ColorScaleDefaults,
    ColorScaleDefaultsPart {
        #[doc = "Indexed by category. A category past the end of the sequence is unmapped — how that reads (an error, an na value, …) is the consumer's call, as with a missing default."]
        discrete: ThemeColor,
        #[doc = "Interpolated between entries across the data range, in the"]
        #[doc = "consumer's default color space."]
        continuous: ThemeColor,
    }
);

scale_defaults!(
    /// Default shape sequences for the shape scale, as
    /// shape-registry names — the same spelling
    /// [`PointDefaults::shape`](crate::theme::PointDefaults) uses, so
    /// one registry serves both.
    ShapeScaleDefaults, ShapeScaleDefaultsPart {
        #[doc = "Indexed by category. A category past the end of the sequence is unmapped — how that reads (an error, an na value, …) is the consumer's call, as with a missing default."]
        discrete: Arc<str>,
        #[doc = "Indexed across the data range, for consumers that map a"]
        #[doc = "continuous variable onto a marker progression."]
        continuous: Arc<str>,
    }
);

scale_defaults!(
    /// Default linetype sequences for the linetype scale. The named
    /// constructors in [`crate::style`] (`solid()`, `dashed()`, …)
    /// build entries.
    LinetypeScaleDefaults, LinetypeScaleDefaultsPart {
        #[doc = "Indexed by category. A category past the end of the sequence is unmapped — how that reads (an error, an na value, …) is the consumer's call, as with a missing default."]
        discrete: Arc<[LinetypeStep]>,
        #[doc = "Indexed across the data range, for consumers that map a"]
        #[doc = "continuous variable onto a dash progression."]
        continuous: Arc<[LinetypeStep]>,
    }
);

scale_defaults!(
    /// Default alpha sequences for the alpha scale. Plain values in
    /// `0.0..=1.0` — opacity has no root reference frame, so relative
    /// scaling does not apply.
    AlphaScaleDefaults,
    AlphaScaleDefaultsPart {
        #[doc = "Indexed by category. A category past the end of the sequence is unmapped — how that reads (an error, an na value, …) is the consumer's call, as with a missing default."]
        discrete: f32,
        #[doc = "Interpolated across the data range."]
        continuous: f32,
    }
);

scale_defaults!(
    /// Default size sequences for the size scale (point diameter), as
    /// [`Length`](crate::length::Length)s — an entry anchored to the
    /// root text size
    /// (`Length::Anchored(LengthAnchor::TextSize, m)`) re-levels with
    /// the theme's base size, so one root change moves the whole ramp
    /// while keeping its relative spread. The consumer resolves each
    /// entry against the theme's [`LengthAnchors`](crate::length::LengthAnchors)
    /// at draw time and, for a continuous sequence, interpolates the
    /// resolved pt values.
    SizeScaleDefaults,
    SizeScaleDefaultsPart {
        #[doc = "Indexed by category. A category past the end of the sequence is unmapped — how that reads (an error, an na value, …) is the consumer's call, as with a missing default."]
        discrete: crate::length::Length,
        #[doc = "Interpolated across the data range, after each entry resolves to pt."]
        continuous: crate::length::Length,
    }
);

scale_defaults!(
    /// Default linewidth sequences for the linewidth scale, as
    /// [`Length`](crate::length::Length)s — entries anchored to
    /// `LengthAnchor::LineWidth`
    /// follow `theme.line.linewidth_pt` the way every other linewidth
    /// in the theme does. Resolution and interpolation follow the size
    /// scale's rule.
    LinewidthScaleDefaults,
    LinewidthScaleDefaultsPart {
        #[doc = "Indexed by category. A category past the end of the sequence is unmapped — how that reads (an error, an na value, …) is the consumer's call, as with a missing default."]
        discrete: crate::length::Length,
        #[doc = "Interpolated across the data range, after each entry resolves to pt."]
        continuous: crate::length::Length,
    }
);

/// Default value sequences a scale falls back to when the plot
/// doesn't supply explicit values. Every sequence is optional —
/// `None` means "no opinion", and the consumer falls back to its own
/// ramps.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScaleDefaults {
    /// Color / fill scale defaults.
    pub color: ColorScaleDefaults,
    /// Shape scale defaults.
    pub shape: ShapeScaleDefaults,
    /// Linetype scale defaults.
    pub linetype: LinetypeScaleDefaults,
    /// Alpha scale defaults.
    pub alpha: AlphaScaleDefaults,
    /// Size scale defaults.
    pub size: SizeScaleDefaults,
    /// Linewidth scale defaults.
    pub linewidth: LinewidthScaleDefaults,
}

impl ScaleDefaults {
    /// True when no sequence is set.
    pub fn is_empty(&self) -> bool {
        self.color.is_empty()
            && self.shape.is_empty()
            && self.linetype.is_empty()
            && self.alpha.is_empty()
            && self.size.is_empty()
            && self.linewidth.is_empty()
    }
}

/// Sparse mirror of [`ScaleDefaults`], carried by theme parts.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScaleDefaultsPart {
    /// Optional color-scale override.
    pub color: Option<ColorScaleDefaultsPart>,
    /// Optional shape-scale override.
    pub shape: Option<ShapeScaleDefaultsPart>,
    /// Optional linetype-scale override.
    pub linetype: Option<LinetypeScaleDefaultsPart>,
    /// Optional alpha-scale override.
    pub alpha: Option<AlphaScaleDefaultsPart>,
    /// Optional size-scale override.
    pub size: Option<SizeScaleDefaultsPart>,
    /// Optional linewidth-scale override.
    pub linewidth: Option<LinewidthScaleDefaultsPart>,
}

impl ScaleDefaultsPart {
    /// Apply this override in place onto `concrete`. Set fields win;
    /// unset fields leave `concrete` untouched.
    pub fn apply_to(&self, concrete: &mut ScaleDefaults) {
        if let Some(part) = &self.color {
            part.apply_to(&mut concrete.color);
        }
        if let Some(part) = &self.shape {
            part.apply_to(&mut concrete.shape);
        }
        if let Some(part) = &self.linetype {
            part.apply_to(&mut concrete.linetype);
        }
        if let Some(part) = &self.alpha {
            part.apply_to(&mut concrete.alpha);
        }
        if let Some(part) = &self.size {
            part.apply_to(&mut concrete.size);
        }
        if let Some(part) = &self.linewidth {
            part.apply_to(&mut concrete.linewidth);
        }
    }

    /// The part that means "`self` layered over `base`".
    pub fn merged_over(&self, base: &Self) -> Self {
        fn merge<T>(own: &Option<T>, base: &Option<T>, merged: impl Fn(&T, &T) -> T) -> Option<T>
        where
            T: Clone,
        {
            match (own, base) {
                (None, b) => b.clone(),
                (Some(o), Some(b)) => Some(merged(o, b)),
                (Some(o), None) => Some(o.clone()),
            }
        }
        Self {
            color: merge(
                &self.color,
                &base.color,
                ColorScaleDefaultsPart::merged_over,
            ),
            shape: merge(
                &self.shape,
                &base.shape,
                ShapeScaleDefaultsPart::merged_over,
            ),
            linetype: merge(
                &self.linetype,
                &base.linetype,
                LinetypeScaleDefaultsPart::merged_over,
            ),
            alpha: merge(
                &self.alpha,
                &base.alpha,
                AlphaScaleDefaultsPart::merged_over,
            ),
            size: merge(&self.size, &base.size, SizeScaleDefaultsPart::merged_over),
            linewidth: merge(
                &self.linewidth,
                &base.linewidth,
                LinewidthScaleDefaultsPart::merged_over,
            ),
        }
    }
}
