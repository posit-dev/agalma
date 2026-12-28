//! Cascade containers — wrap a single `Element<T>` with optional
//! per-channel and per-(channel, side) overrides.
//!
//! These are used for chrome categories where the whole element
//! overrides as a unit — grid lines (per-channel) and strips
//! (per-channel, per-side). The axis-specific cascade is richer
//! (per-AxisTheme-field) and lives in [`super::axis`].

use super::element::Element;

/// Container for a single element type that varies per projection
/// channel (no per-side distinction). Used for grid lines, which span
/// the panel and aren't anchored to a particular side.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PerChannel<T> {
    /// Applies to every channel unless overridden by `by_channel[i]`.
    pub all: Element<T>,
    /// Per-channel override. `by_channel[i]` overrides `all` for
    /// channel `i`. Channel numbering is projection-defined
    /// (Cartesian = x / y; Polar = theta / radius; Ternary = the
    /// three vertex channels). Two-channel projections use only the
    /// first two slots.
    pub by_channel: [Element<T>; 3],
}

impl<T> PerChannel<T> {
    /// Construct with `all = Set(value)` and every channel override
    /// inheriting.
    pub fn new(value: T) -> Self {
        Self {
            all: Element::Set(value),
            by_channel: [Element::Inherit, Element::Inherit, Element::Inherit],
        }
    }

    /// Resolve for channel `ch`. Walks `by_channel[ch]` → `all`.
    /// Returns the first non-`Inherit` element. `Blank` short-circuits
    /// to `None`.
    pub fn resolve(&self, ch: u8) -> Option<&T> {
        let i = ch as usize;
        debug_assert!(i < 3, "channel index out of range: {ch}");
        let parent = self.all.as_set();
        self.by_channel.get(i).and_then(|e| e.cascade(parent))
    }
}

impl<T: Default> Default for PerChannel<T> {
    fn default() -> Self {
        Self {
            all: Element::Set(T::default()),
            by_channel: [Element::Inherit, Element::Inherit, Element::Inherit],
        }
    }
}

/// Container for a single element type that varies per
/// (projection channel, side). Used for strip backgrounds / strip
/// text — strips on different facet sides can be styled
/// independently.
///
/// Side 0 / 1 follows the same convention as the axis container:
/// - Cartesian: ch 0 side 0 = bottom, side 1 = top;
///   ch 1 side 0 = left,   side 1 = right.
/// - Polar:     ch 0 side 0 = outer perimeter, side 1 = inner;
///   ch 1 side 0 = primary spoke,   side 1 = secondary.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Sided<T> {
    /// Applies to every (channel, side) unless overridden.
    pub all: Element<T>,
    /// Per-channel override. `by_channel[ch]` applies to both sides
    /// of channel `ch` unless `by_channel_side[ch][side]` overrides
    /// further.
    pub by_channel: [Element<T>; 2],
    /// Per-(channel, side) override. Most specific.
    pub by_channel_side: [[Element<T>; 2]; 2],
}

impl<T> Sided<T> {
    /// Construct with `all = Set(value)` and every override
    /// inheriting.
    pub fn new(value: T) -> Self {
        Self {
            all: Element::Set(value),
            by_channel: [Element::Inherit, Element::Inherit],
            by_channel_side: [
                [Element::Inherit, Element::Inherit],
                [Element::Inherit, Element::Inherit],
            ],
        }
    }

    /// Resolve for `(ch, side)`. Walks
    /// `by_channel_side[ch][side]` → `by_channel[ch]` → `all`,
    /// returning the first non-`Inherit` element. `Blank` short-
    /// circuits to `None`.
    pub fn resolve(&self, ch: u8, side: u8) -> Option<&T> {
        let ci = ch as usize;
        let si = side as usize;
        debug_assert!(ci < 2 && si < 2, "channel/side out of range: {ch}, {side}");
        let all = self.all.as_set();
        let by_ch = self.by_channel.get(ci).and_then(|e| e.cascade(all)).or(all);
        self.by_channel_side
            .get(ci)
            .and_then(|row| row.get(si))
            .and_then(|e| e.cascade(by_ch))
    }
}

/// Container for a sparse layer that alternates by position — `all`
/// applies everywhere, `odd` / `even` override it by parity. Used for
/// table body rows, where striping is a parity override on the shared
/// row theme rather than a separate element.
///
/// Unlike [`PerChannel`] and [`Sided`], which wrap `Element<T>` and
/// cascade wholesale, the layers here are sparse structs that cascade
/// per field, in the `AxisTheme` style — the container only orders the
/// layers; the layer type does the merging.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Alternating<T> {
    /// Applies to every position.
    pub all: T,
    /// Overrides `all` on odd positions (1st, 3rd, …).
    pub odd: T,
    /// Overrides `all` on even positions (2nd, 4th, …).
    pub even: T,
}

impl<T: Default> Alternating<T> {
    /// Construct with `all` set and both parity layers empty.
    pub fn new(all: T) -> Self {
        Self {
            all,
            odd: T::default(),
            even: T::default(),
        }
    }
}

impl<T> Alternating<T> {
    /// The layers for a 0-based position, least specific first. The
    /// first position counts as odd.
    pub fn layers(&self, index: usize) -> [&T; 2] {
        if index % 2 == 0 {
            [&self.all, &self.odd]
        } else {
            [&self.all, &self.even]
        }
    }
}

impl<T: Default> Default for Alternating<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: Default> Default for Sided<T> {
    fn default() -> Self {
        Self {
            all: Element::Set(T::default()),
            by_channel: [Element::Inherit, Element::Inherit],
            by_channel_side: [
                [Element::Inherit, Element::Inherit],
                [Element::Inherit, Element::Inherit],
            ],
        }
    }
}

// ─── Part-carrying containers ───────────────────────────────────────────────
//
// The same containers holding element *parts* rather than elements —
// the shape a `ThemePart` carries. Application merges slot by slot
// (`Inherit` keeps the base slot: a part container's layers always
// materialize, so `Inherit` must read as no-opinion), and composition
// layers one part container over another.

use super::element::{compose_slot, merge_slot_keep, ElementPartOf, MergeOver};

impl<P> PerChannel<P> {
    /// Merge this part container over `base`, slot by slot.
    pub(crate) fn apply_slots_to(&self, base: &mut PerChannel<P::Base>)
    where
        P: ElementPartOf,
    {
        merge_slot_keep(&mut base.all, &self.all);
        for ch in 0..3 {
            merge_slot_keep(&mut base.by_channel[ch], &self.by_channel[ch]);
        }
    }
}

impl<P: ElementPartOf> MergeOver for PerChannel<P> {
    /// Slot by slot: set-over-set merges content, anything `self`
    /// states outright wins, and an unstated slot keeps `base`'s.
    fn merged_over(&self, base: &Self) -> Self {
        Self {
            all: compose_slot(&self.all, &base.all),
            by_channel: std::array::from_fn(|ch| {
                compose_slot(&self.by_channel[ch], &base.by_channel[ch])
            }),
        }
    }
}

impl<P> Sided<P> {
    /// Merge this part container over `base`, slot by slot.
    pub(crate) fn apply_slots_to(&self, base: &mut Sided<P::Base>)
    where
        P: ElementPartOf,
    {
        merge_slot_keep(&mut base.all, &self.all);
        for ch in 0..2 {
            merge_slot_keep(&mut base.by_channel[ch], &self.by_channel[ch]);
            for side in 0..2 {
                merge_slot_keep(
                    &mut base.by_channel_side[ch][side],
                    &self.by_channel_side[ch][side],
                );
            }
        }
    }
}

impl<P: ElementPartOf> MergeOver for Sided<P> {
    /// Slot by slot: set-over-set merges content, anything `self`
    /// states outright wins, and an unstated slot keeps `base`'s.
    fn merged_over(&self, base: &Self) -> Self {
        Self {
            all: compose_slot(&self.all, &base.all),
            by_channel: [
                compose_slot(&self.by_channel[0], &base.by_channel[0]),
                compose_slot(&self.by_channel[1], &base.by_channel[1]),
            ],
            by_channel_side: [
                [
                    compose_slot(&self.by_channel_side[0][0], &base.by_channel_side[0][0]),
                    compose_slot(&self.by_channel_side[0][1], &base.by_channel_side[0][1]),
                ],
                [
                    compose_slot(&self.by_channel_side[1][0], &base.by_channel_side[1][0]),
                    compose_slot(&self.by_channel_side[1][1], &base.by_channel_side[1][1]),
                ],
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::Length;
    use crate::theme::{LineElement, RectElement};

    #[test]
    fn per_channel_resolves_by_channel_then_root() {
        let mut pc = PerChannel::new(LineElement {
            linewidth_pt: Some(Length::Abs(1.0)),
            ..LineElement::default()
        });
        let override_line = LineElement {
            linewidth_pt: Some(Length::Abs(2.0)),
            ..LineElement::default()
        };
        pc.by_channel[1] = Element::Set(override_line.clone());

        let ch0 = pc.resolve(0).unwrap();
        let ch1 = pc.resolve(1).unwrap();
        assert_eq!(ch0.linewidth_pt, Some(Length::Abs(1.0))); // from root
        assert_eq!(ch1.linewidth_pt, Some(Length::Abs(2.0))); // from override
    }

    #[test]
    fn per_channel_blank_overrides_root() {
        let mut pc = PerChannel::new(LineElement {
            linewidth_pt: Some(Length::Abs(1.0)),
            ..LineElement::default()
        });
        pc.by_channel[0] = Element::Blank;

        assert!(pc.resolve(0).is_none()); // Blank short-circuits
        assert!(pc.resolve(1).is_some()); // other channel still uses root
    }

    #[test]
    fn sided_resolves_most_specific_first() {
        let mut s = Sided::new(RectElement {
            linewidth_pt: Some(Length::Abs(1.0)),
            ..RectElement::default()
        });
        let ch_override = RectElement {
            linewidth_pt: Some(Length::Abs(2.0)),
            ..RectElement::default()
        };
        let side_override = RectElement {
            linewidth_pt: Some(Length::Abs(3.0)),
            ..RectElement::default()
        };
        s.by_channel[0] = Element::Set(ch_override);
        s.by_channel_side[0][1] = Element::Set(side_override);

        let r00 = s.resolve(0, 0).unwrap();
        let r01 = s.resolve(0, 1).unwrap();
        let r10 = s.resolve(1, 0).unwrap();

        assert_eq!(r00.linewidth_pt, Some(Length::Abs(2.0))); // from by_channel
        assert_eq!(r01.linewidth_pt, Some(Length::Abs(3.0))); // from by_channel_side
        assert_eq!(r10.linewidth_pt, Some(Length::Abs(1.0))); // from root
    }
}
