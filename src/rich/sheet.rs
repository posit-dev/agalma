//! The selector style sheet a rich-text run resolves through, its
//! default selector table, and the sparse theme-side part that edits
//! it.
//!
//! [`RichTextStyleSheet::new`] ships the classic default sheet's
//! values against palette-relative colours;
//! [`RichTextStyleSheet::empty`] gives a blank slate.
//! [`RichTextSheetPart`] is the sparse form a theme part carries: a
//! base choice plus per-selector overlays and removals.

use std::collections::HashMap;

use super::length::{
    em, pt, relative, rem, FieldSet, LengthSpec, LineHeightSpec, RichMargin, StyleField,
};
use super::style::StyleDelta;
use crate::palette::ThemeColor;
use crate::style::HAlign;

// ─── RichTextStyleSheet ─────────────────────────────────────────────────────

/// Lookup table from selector names to [`StyleDelta`]. Constructed
/// via [`RichTextStyleSheet::new`] (with the default style sheet) or
/// [`RichTextStyleSheet::empty`] (blank slate); extend with
/// [`RichTextStyleSheet::set`].
///
/// Reserved names populated by `new()`:
/// - Root: `base`.
/// - Inline markdown: `em`, `strong`, `underline`, `del`, `code`,
///   `sup`, `sub`, `link`, `outline`.
/// - Block markdown: `paragraph`, `h1`..`h6`, `block_quote`, `list`,
///   `list_ordered`, `list_item`, `list_item_body`, `code_block`,
///   `hr`.
/// - Images: `img` (both inline and block image tags) and
///   `broken_image` (the placeholder for one that cannot be read).
///
/// Custom class names (from `{.warning …}` spans, `:::note …:::`
/// divs, etc.) are user-supplied via `set`. On a class-selector
/// lookup, `.name` first tries the sheet; a text layer may then fall
/// back to reading `name` as a CSS colour keyword. A `{#name …}` span looks up
/// `#name` verbatim, so ids and classes share the map without
/// colliding.
///
/// **A sheet is immutable once installed.** Caches key on the `Arc`
/// identity of the sheet they shaped against; mutating a sheet that a
/// live cache has already seen would leave stale entries. Build a new
/// sheet instead.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RichTextStyleSheet {
    entries: HashMap<String, StyleDelta>,
}

impl Default for RichTextStyleSheet {
    fn default() -> Self {
        Self::new()
    }
}

impl RichTextStyleSheet {
    /// Empty sheet — no defaults. Use for full manual control.
    pub fn empty() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Sheet with the default style sheet's values for every reserved selector.
    /// See the type docs for the complete list.
    pub fn new() -> Self {
        let mut s = Self::empty();
        s.install_root_defaults();
        s.install_inline_defaults();
        s.install_heading_defaults();
        s.install_block_defaults();
        s
    }

    /// The root selector every document starts from.
    ///
    /// Deliberately empty. The classic default sheet sets a `1.6`
    /// line height here because its base style *is* the caller's
    /// style; here the caller passes a [`TextStyle`] that
    /// [`ResolvedStyle::from_base`] already folds in, so a value on
    /// `base` would be the one field of that style the sheet
    /// overrides — leaving a chrome slot unable to reach its own
    /// theme's line height. A document that wants that leading
    /// asks for it on the style it passes, or sets `base` itself.
    ///
    /// [`TextStyle`]: crate::text::TextStyle
    fn install_root_defaults(&mut self) {
        self.set("base", StyleDelta::empty());
    }

    fn install_inline_defaults(&mut self) {
        self.set(
            "em",
            StyleDelta {
                italic: Some(true),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "strong",
            StyleDelta {
                weight: Some(700),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "underline",
            StyleDelta {
                underline: Some(true),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "del",
            StyleDelta {
                strikethrough: Some(true),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "code",
            StyleDelta {
                family: Some("monospace".to_string()),
                size: Some(relative(0.85)),
                background: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.07)),
                // Small chip: horizontal padding reserves shape space
                // (the shaper reserves inline space for it), vertical
                // padding inflates the visible rect without changing
                // line height.
                padding: Some(RichMargin::all(rem(3.0 / 16.0))),
                border_radius: Some(rem(3.0 / 16.0)),
                ..StyleDelta::empty()
            },
        );
        // `sup` / `sub` shrink once per nesting level, not once per
        // ancestor: `skip_inherit` on `Size` reads the grandparent, so
        // `x^a^^b^` keeps `b` at the same size as `a`.
        self.set(
            "sup",
            StyleDelta {
                size: Some(em(0.5)),
                baseline: Some(em(1.0)),
                skip_inherit: FieldSet::of(&[StyleField::Size]),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "sub",
            StyleDelta {
                size: Some(em(0.5)),
                baseline: Some(em(-0.2)),
                skip_inherit: FieldSet::of(&[StyleField::Size]),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "link",
            StyleDelta {
                color: Some(ThemeColor::Accent),
                ..StyleDelta::empty()
            },
        );
        // Paper-filled glyphs with an ink outline — legible over busy
        // backgrounds. The classic `out` tag.
        self.set(
            "outline",
            StyleDelta {
                color: Some(ThemeColor::Paper),
                text_stroke: Some(ThemeColor::Ink),
                text_stroke_width: Some(rem(1.0 / 16.0)),
                ..StyleDelta::empty()
            },
        );
    }

    fn install_heading_defaults(&mut self) {
        // A hairline rule under h1 / h2, matching classic_style.
        let rule = |width: LengthSpec| StyleDelta {
            border_color: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.07)),
            border_width: Some(RichMargin::new(pt(0.0), pt(0.0), width, pt(0.0))),
            padding: Some(RichMargin::new(pt(0.0), pt(0.0), em(0.3), pt(0.0))),
            ..StyleDelta::empty()
        };
        let heading = |size: f64, extra: StyleDelta| StyleDelta {
            size: Some(relative(size)),
            weight: Some(700),
            lineheight: Some(LineHeightSpec::Mult(1.2)),
            margin: Some(RichMargin::new(em(1.0), pt(0.0), rem(1.0), pt(0.0))),
            ..extra
        };
        self.set("h1", heading(2.25, rule(rem(1.0 / 16.0))));
        self.set("h2", heading(1.75, rule(rem(1.0 / 16.0))));
        self.set("h3", heading(1.5, StyleDelta::empty()));
        self.set("h4", heading(1.25, StyleDelta::empty()));
        self.set("h5", heading(1.0, StyleDelta::empty()));
        self.set(
            "h6",
            heading(
                1.0,
                StyleDelta {
                    color: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.53)),
                    ..StyleDelta::empty()
                },
            ),
        );
    }

    fn install_block_defaults(&mut self) {
        self.set(
            "paragraph",
            StyleDelta {
                margin: Some(RichMargin::new(pt(0.0), pt(0.0), rem(1.0), pt(0.0))),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "block_quote",
            StyleDelta {
                color: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.53)),
                border_color: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.2)),
                // Start-side bar only.
                border_width: Some(RichMargin::new(pt(0.0), pt(0.0), pt(0.0), rem(0.25))),
                padding: Some(RichMargin::new(pt(0.0), pt(0.0), pt(0.0), em(1.0))),
                margin: Some(RichMargin::new(rem(1.0), pt(0.0), rem(1.0), pt(0.0))),
                ..StyleDelta::empty()
            },
        );
        // Lists indent from surrounding prose through the container's
        // start padding; the item markers draw into that gutter.
        let list_container = StyleDelta {
            margin: Some(RichMargin::new(rem(1.0), pt(0.0), rem(1.0), pt(0.0))),
            padding: Some(RichMargin::new(pt(0.0), pt(0.0), pt(0.0), em(2.0))),
            ..StyleDelta::empty()
        };
        self.set("list", list_container.clone());
        self.set("list_ordered", list_container);
        self.set(
            "list_item",
            StyleDelta {
                bullet: Some(
                    ["•", "◦", "▪", "▫", "‣", "⁃"]
                        .iter()
                        .map(|s| s.to_string())
                        .collect(),
                ),
                ..StyleDelta::empty()
            },
        );
        // `list_item_body` styles the paragraph a tight-list item's
        // body opens in. Empty by default — tight items stack with
        // no extra vertical margin. Loose items instead style their
        // body as `paragraph` (which carries a bottom margin).
        self.set("list_item_body", StyleDelta::empty());
        self.set(
            "code_block",
            StyleDelta {
                family: Some("monospace".to_string()),
                size: Some(relative(0.85)),
                lineheight: Some(LineHeightSpec::Mult(1.45)),
                background: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.07)),
                padding: Some(RichMargin::all(em(1.0))),
                border_radius: Some(rem(3.0 / 16.0)),
                margin: Some(RichMargin::new(rem(1.0), pt(0.0), rem(1.0), pt(0.0))),
                ..StyleDelta::empty()
            },
        );
        // Images. the classic `img = style(align = "center", border =
        // NA)`: a block image centres in its container, and the entry
        // carries no border, since a block image's paragraph takes
        // this style and would otherwise draw one around itself.
        self.set(
            "img",
            StyleDelta {
                align: Some(HAlign::Center),
                ..StyleDelta::empty()
            },
        );
        // The placeholder an unreadable image draws: the classic black
        // square with a red cross. `border_*` paints the frame,
        // `color` and `text_stroke_width` the cross, so a caller can
        // restyle both without new vocabulary. R's `lwd` is 1/96 in,
        // making its 4 and 2 three points and one and a half.
        self.set(
            "broken_image",
            StyleDelta {
                border_color: Some(ThemeColor::Fixed(zygos::color::rgb(0.0, 0.0, 0.0))),
                border_width: Some(RichMargin::all(pt(3.0))),
                color: Some(ThemeColor::Fixed(zygos::color::rgb(1.0, 0.0, 0.0))),
                text_stroke_width: Some(pt(1.5)),
                ..StyleDelta::empty()
            },
        );
        self.set(
            "hr",
            StyleDelta {
                border_color: Some(ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.07)),
                // Bottom-only border. The layout pass stretches the
                // block's shape width to the run's full content width
                // post-hoc, so the line spans the whole column even
                // though the block has no shaped text.
                border_width: Some(RichMargin::new(pt(0.0), pt(0.0), rem(1.0 / 16.0), pt(0.0))),
                margin: Some(RichMargin::new(rem(1.0), pt(0.0), rem(1.0), pt(0.0))),
                ..StyleDelta::empty()
            },
        );
    }

    /// Add or replace the delta for `name`. Returns `&mut Self` so
    /// `.set(...).set(...)` chains.
    pub fn set(&mut self, name: impl Into<String>, delta: StyleDelta) -> &mut Self {
        self.entries.insert(name.into(), delta);
        self
    }

    /// Look up a selector by name. Returns `None` if the name isn't
    /// in the sheet. Callers of `.name`-style lookups may fall back
    /// to a CSS colour keyword on `None`.
    pub fn get(&self, name: &str) -> Option<&StyleDelta> {
        self.entries.get(name)
    }

    /// Iterate over every selector in the sheet with its delta, in
    /// unspecified order.
    ///
    /// The counterpart to [`Self::set`]: enough to copy a sheet
    /// selector by selector, which is how one is reproduced somewhere
    /// the original couldn't reach.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &StyleDelta)> + '_ {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// How many selectors the sheet carries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the sheet carries no selectors.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// ─── Sheet parts ────────────────────────────────────────────────────────────

/// The base a [`RichTextSheetPart`] builds on when applied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RichTextSheetBase {
    /// The sheet in place where the part lands — the part's entries
    /// overlay whatever is there. The default.
    #[default]
    Inherit,
    /// The default style sheet ([`RichTextStyleSheet::new`]),
    /// regardless of what is in place.
    Default,
    /// A blank sheet ([`RichTextStyleSheet::empty`]).
    Empty,
}

/// Sparse mirror of a [`RichTextStyleSheet`], carried by theme parts:
/// a base choice plus per-selector overlays, where a `None` entry
/// removes the selector.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RichTextSheetPart {
    /// The base the entries overlay.
    pub base: RichTextSheetBase,
    /// Selector overlays: a `Some` delta overlays the selector per
    /// field, a `None` removes it.
    pub entries: HashMap<String, Option<StyleDelta>>,
}

impl RichTextSheetPart {
    /// True when the part states nothing.
    pub fn is_empty(&self) -> bool {
        self.base == RichTextSheetBase::Inherit && self.entries.is_empty()
    }

    /// Apply this override in place onto `sheet`.
    pub fn apply_to(&self, sheet: &mut RichTextStyleSheet) {
        let mut entries: HashMap<String, StyleDelta> = match self.base {
            RichTextSheetBase::Inherit => sheet
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
            RichTextSheetBase::Default => RichTextStyleSheet::new()
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
            RichTextSheetBase::Empty => HashMap::new(),
        };
        for (name, delta) in &self.entries {
            match delta {
                None => {
                    entries.remove(name);
                }
                Some(d) => {
                    let merged = entries
                        .get(name)
                        .map(|existing| existing.overlay(d))
                        .unwrap_or_else(|| d.clone());
                    entries.insert(name.clone(), merged);
                }
            }
        }
        let mut out = RichTextStyleSheet::empty();
        for (name, delta) in entries {
            out.set(name, delta);
        }
        *sheet = out;
    }

    /// The part that means "`self` layered over `base`": a base
    /// choice of `Inherit` takes `base`'s, and entries compose per
    /// selector — a removal in `self` wins, a delta over a removal
    /// redefines the selector.
    pub fn merged_over(&self, base: &Self) -> Self {
        let mut entries = base.entries.clone();
        for (name, delta) in &self.entries {
            match delta {
                None => {
                    entries.insert(name.clone(), None);
                }
                Some(d) => {
                    let composed = match entries.get(name) {
                        Some(Some(existing)) => existing.overlay(d),
                        // Absent, or removed by `base`: `self`
                        // redefines the selector.
                        _ => d.clone(),
                    };
                    entries.insert(name.clone(), Some(composed));
                }
            }
        }
        Self {
            base: if self.base == RichTextSheetBase::Inherit {
                base.base
            } else {
                self.base
            },
            entries,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich::style::ResolvedStyle;
    use crate::text::TextStyle;

    fn base() -> ResolvedStyle {
        ResolvedStyle::from_base(&TextStyle::new(10.0))
    }

    #[test]
    fn default_sheet_populates_reserved_selectors() {
        let sheet = RichTextStyleSheet::new();
        for name in [
            "base",
            "em",
            "strong",
            "underline",
            "del",
            "code",
            "code_block",
            "sup",
            "sub",
            "link",
            "outline",
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "paragraph",
            "block_quote",
            "list",
            "list_ordered",
            "list_item",
            "list_item_body",
            "hr",
        ] {
            assert!(sheet.get(name).is_some(), "missing sheet entry: {name}");
        }
    }

    #[test]
    fn strong_delta_has_bold_weight() {
        assert_eq!(
            RichTextStyleSheet::new().get("strong").unwrap().weight,
            Some(700)
        );
    }

    #[test]
    fn em_delta_toggles_italic() {
        assert_eq!(
            RichTextStyleSheet::new().get("em").unwrap().italic,
            Some(true)
        );
    }

    #[test]
    fn sup_and_sub_shift_in_opposite_directions() {
        let sheet = RichTextStyleSheet::new();
        let up = sheet.get("sup").unwrap().baseline.unwrap();
        let down = sheet.get("sub").unwrap().baseline.unwrap();
        let b = base();
        assert!(up.resolve(0.0, 10.0, 10.0) > 0.0);
        assert!(down.resolve(0.0, 10.0, 10.0) < 0.0);
        // Both shrink relative to their own em.
        let sup = b.apply(sheet.get("sup").unwrap(), &b, 10.0);
        assert!(sup.size_pt < b.size_pt);
    }

    #[test]
    fn heading_sizes_ascend_h6_to_h1() {
        let sheet = RichTextStyleSheet::new();
        let s = |name: &str| match sheet.get(name).unwrap().size {
            Some(LengthSpec::Relative(m)) => m,
            other => panic!("expected a relative size on {name}, got {other:?}"),
        };
        assert!(s("h1") > s("h2"));
        assert!(s("h2") > s("h3"));
        assert!(s("h3") > s("h4"));
        assert!(s("h4") > s("h5"));
    }

    #[test]
    fn links_are_colored_but_not_underlined() {
        let link = RichTextStyleSheet::new().get("link").unwrap().clone();
        assert_eq!(link.color, Some(ThemeColor::Accent));
        assert_eq!(link.underline, None);
    }

    #[test]
    fn horizontal_rule_draws_on_its_bottom_edge() {
        let hr = RichTextStyleSheet::new().get("hr").unwrap().clone();
        let w = hr.border_width.unwrap();
        assert_eq!(w.top, pt(0.0));
        assert_ne!(w.bottom, pt(0.0));
    }

    #[test]
    fn lists_indent_through_container_padding() {
        let list = RichTextStyleSheet::new().get("list").unwrap().clone();
        assert_eq!(list.padding.unwrap().left, em(2.0));
    }

    #[test]
    fn bullet_set_covers_six_nesting_levels() {
        let item = RichTextStyleSheet::new().get("list_item").unwrap().clone();
        assert_eq!(item.bullet.unwrap().len(), 6);
    }

    #[test]
    fn iter_visits_every_selector_that_was_set() {
        let mut sheet = RichTextStyleSheet::empty();
        sheet.set(
            "em",
            StyleDelta {
                italic: Some(true),
                ..StyleDelta::empty()
            },
        );
        sheet.set(
            "strong",
            StyleDelta {
                weight: Some(700),
                ..StyleDelta::empty()
            },
        );

        let mut names: Vec<&str> = sheet.iter().map(|(name, _)| name).collect();
        names.sort_unstable();
        assert_eq!(names, ["em", "strong"]);
        assert_eq!(sheet.len(), 2);
        assert!(!sheet.is_empty());
    }

    /// Copying a sheet selector by selector reproduces it — the property
    /// that lets a sheet be rebuilt where the original can't reach.
    #[test]
    fn a_sheet_can_be_rebuilt_from_its_iter() {
        let original = RichTextStyleSheet::new();
        let mut copy = RichTextStyleSheet::empty();
        for (name, delta) in original.iter() {
            copy.set(name, delta.clone());
        }
        assert_eq!(copy, original);
    }

    #[test]
    fn empty_sheet_has_no_entries() {
        assert!(RichTextStyleSheet::empty().get("strong").is_none());
    }

    #[test]
    fn set_overwrites_default() {
        let mut s = RichTextStyleSheet::new();
        s.set(
            "strong",
            StyleDelta {
                weight: Some(900),
                ..StyleDelta::empty()
            },
        );
        assert_eq!(s.get("strong").unwrap().weight, Some(900));
    }
}
