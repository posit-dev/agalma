//! The theme's sparse font specification — the full modern font axis
//! surface (family chain, weight, width, style with oblique angle,
//! OpenType features, variable-font variations), spelled in the
//! [`crate::font`] vocabulary.
//!
//! Each field is `Option<>` so it cascades independently through the
//! element hierarchy: a child can override `weight` while inheriting
//! `family`, etc. List fields (`features`, `variations`) merge — child
//! entries replace parent entries with the same tag; other parent
//! entries carry through.

use crate::font::{FontFamilyEntry, FontFeature, FontStyle, FontVariation, FontWeight, FontWidth};

/// Sparse font spec — every field cascades independently. `None` walks
/// up the inheritance chain; a `Some` at any level wins.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FontSpec {
    /// Font-family fallback chain, most preferred first — named faces
    /// and generic categories mixed freely, as CSS `font-family`. A
    /// lone generic family is a one-entry chain; generic entries are
    /// resolved by the host shaper.
    pub family: Option<Vec<FontFamilyEntry>>,
    /// Weight axis — numeric (`FontWeight(450)`) or named constant
    /// (`FontWeight::REGULAR`).
    pub weight: Option<FontWeight>,
    /// Width axis — semantic constants from `UltraCondensed` to
    /// `UltraExpanded`.
    pub width: Option<FontWidth>,
    /// Style axis — upright, italic, or oblique-with-angle.
    pub style: Option<FontStyle>,
    /// OpenType feature toggles (`liga`, `kern`, `tnum`, `ss01`, …).
    /// Merged with parent by tag.
    pub features: Vec<FontFeature>,
    /// Variable-font variation axes (`wght`, `wdth`, `slnt`, `opsz`).
    /// Merged with parent by tag.
    pub variations: Vec<FontVariation>,
}

impl FontSpec {
    /// Merge `over` into `self`: `Some` fields on `over` win; lists
    /// merge by tag (child replaces parent entries with the same
    /// tag).
    pub fn cascade(&self, over: &FontSpec) -> FontSpec {
        FontSpec {
            family: over.family.clone().or_else(|| self.family.clone()),
            weight: over.weight.or(self.weight),
            width: over.width.or(self.width),
            style: over.style.or(self.style),
            features: merge_by_tag(&self.features, &over.features, |f| f.tag),
            variations: merge_by_tag(&self.variations, &over.variations, |v| v.tag),
        }
    }
}

fn merge_by_tag<T: Clone, F: Fn(&T) -> [u8; 4]>(parent: &[T], child: &[T], tag: F) -> Vec<T> {
    let mut out: Vec<T> = parent.to_vec();
    for c in child {
        let ct = tag(c);
        if let Some(slot) = out.iter_mut().find(|p| tag(p) == ct) {
            *slot = c.clone();
        } else {
            out.push(c.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::GenericFamilyKind;

    #[test]
    fn font_spec_cascade_per_field() {
        let parent = FontSpec {
            family: Some(vec![FontFamilyEntry::Generic(GenericFamilyKind::SansSerif)]),
            weight: Some(FontWeight::REGULAR),
            ..FontSpec::default()
        };
        let child = FontSpec {
            weight: Some(FontWeight::BOLD),
            ..FontSpec::default()
        };
        let merged = parent.cascade(&child);
        // Family inherits from parent (child didn't set it).
        assert_eq!(
            merged.family,
            Some(vec![FontFamilyEntry::Generic(GenericFamilyKind::SansSerif)])
        );
        // Weight overridden by child.
        assert_eq!(merged.weight, Some(FontWeight::BOLD));
    }

    #[test]
    fn font_features_merge_by_tag() {
        let parent = FontSpec {
            features: vec![FontFeature::new(*b"liga", 1), FontFeature::new(*b"kern", 1)],
            ..FontSpec::default()
        };
        let child = FontSpec {
            features: vec![
                FontFeature::new(*b"kern", 0), // override
                FontFeature::new(*b"ss01", 1), // new
            ],
            ..FontSpec::default()
        };
        let merged = parent.cascade(&child);
        let kern = merged.features.iter().find(|f| f.tag == *b"kern").unwrap();
        assert_eq!(kern.value, 0); // child wins for same tag
        assert!(merged.features.iter().any(|f| f.tag == *b"liga")); // parent kept
        assert!(merged.features.iter().any(|f| f.tag == *b"ss01")); // child added
    }
}
