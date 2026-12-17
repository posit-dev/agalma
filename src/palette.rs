//! Palette colors: three semantic anchors (`paper` / `ink` /
//! `accent`) plus a named-color map ([`Palette`]), its sparse override
//! ([`PalettePart`]), and [`ThemeColor`], a color expressed in palette
//! terms and resolved against a palette at draw time.
//!
//! Swapping `paper` ↔ `ink` inverts every element that references
//! them, which is how a dark theme is a one-line `invert()`.
//! `ThemeColor::Fixed(...)` remains available for the rare case where
//! a color should be locked regardless of palette.

use zygos::color::rgb;

// `ThemeColor::Fixed` carries a zygos `Color`; re-exported so a
// consumer naming the palette anchors doesn't need its own zygos
// dependency.
pub use zygos::color::{lerp_color, Color, ColorSpace};

/// Three semantic color anchors that every theme element references,
/// plus a free-form map of **named colors** — each defined in palette
/// terms (anchors and mixes of them included) and addressed by theme
/// elements as [`ThemeColor::Named`]. The named map is where a theme's
/// grey levels live: the default palette registers the `theme_gray`
/// ramp so every consumer references one name, and changing a level
/// is one edit rather than a sweep of literals.
///
/// - `paper` — background anchor (panel + plot backgrounds, light grids
///   in light themes / dark grids in dark themes).
/// - `ink` — foreground anchor (text, axis lines, panel borders,
///   default stroke color for geoms).
/// - `accent` — highlight anchor (default fill color for geoms when
///   no fill channel is bound; legend / strip accents).
///
/// The default ramp, all paper → ink mixes:
///
/// | name | level | use in the default theme |
/// |---|---|---|
/// | `"panel"` | 0.08 (grey92) | panel fill, legend key swatch, table body fill |
/// | `"strip"` | 0.15 (grey85) | facet strip, table row groups / spanner / grand summary |
/// | `"strip_text"` | 0.9 (grey10) | strip and table row-group text |
/// | `"tick"` | 0.8 (grey20) | tick marks, `bw()`'s borders |
/// | `"tick_text"` | 0.7 (grey30) | tick labels |
/// | `"grid"` | 0.0 (paper) | panel grid lines, the default table's rules |
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Palette {
    /// Background anchor.
    pub paper: Color,
    /// Foreground anchor.
    pub ink: Color,
    /// Highlight anchor.
    pub accent: Color,
    /// Named colors addressable as [`ThemeColor::Named`]. Definitions
    /// may reference the anchors, mixes and other named colors; an
    /// unknown name or a reference cycle resolves to `ink`.
    ///
    /// Held by value, so cloning a palette clones the map. Hot paths
    /// that key on a palette — the rich-text shaping cache — intern it
    /// once and compare by id rather than cloning or comparing the map
    /// per lookup.
    pub named: std::collections::BTreeMap<String, ThemeColor>,
}

impl Palette {
    /// Construct a palette from explicit anchors, registering the
    /// default named ramp (see the type docs). Redefine a level with
    /// [`Self::set_named`]; start from an empty map by clearing
    /// `named` directly.
    #[inline]
    pub fn new(paper: Color, ink: Color, accent: Color) -> Self {
        Self {
            paper,
            ink,
            accent,
            named: Self::default_named(),
        }
    }

    /// Register or replace a named color. Existing elements referencing
    /// the name resolve against the new definition at next render.
    pub fn set_named(&mut self, name: impl Into<String>, color: ThemeColor) {
        self.named.insert(name.into(), color);
    }

    /// The default theme's named ramp — ggplot2's `theme_gray` grey
    /// levels as paper → ink mixes (see the type docs for the table).
    fn default_named() -> std::collections::BTreeMap<String, ThemeColor> {
        let grey = |t: f64| ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, t);
        [
            ("panel", grey(0.08)),
            ("strip", grey(0.15)),
            ("strip_text", grey(0.9)),
            ("tick", grey(0.8)),
            ("tick_text", grey(0.7)),
            ("grid", grey(0.0)),
        ]
        .into_iter()
        .map(|(name, color)| (name.to_string(), color))
        .collect()
    }
}

impl Default for Palette {
    /// Light palette: pure-white paper, black ink, muted-blue accent,
    /// and the default named ramp. Paper at 1.0 lets
    /// `ThemeColor::mix(Paper, Ink, t)` produce exact grey-`100*(1-t)`
    /// levels — so theme defaults can address ggplot2 anchor greys
    /// (grey92, grey85, grey30, …) directly.
    fn default() -> Self {
        Self::new(
            rgb(1.0, 1.0, 1.0),
            rgb(0.0, 0.0, 0.0),
            rgb(0.20, 0.45, 0.85),
        )
    }
}

/// Sparse palette override — the palette analogue of a theme part.
/// Each anchor overrides individually, and `named` merges per entry
/// over the base palette's map, so a part can add one named color
/// without restating the ramp it sits beside.
///
/// A named definition is stored as written and resolves against the
/// *merged* map at draw time: one that references the very name it
/// redefines forms a resolution cycle and falls back to `ink`, the
/// same as any other cycle. To redefine a level in terms of its base
/// definition reads the palette's current definition — substituted at
/// apply time, so the same part re-levels whatever palette it lands on.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PalettePart {
    /// Background-anchor override.
    pub paper: Option<Color>,
    /// Foreground-anchor override.
    pub ink: Option<Color>,
    /// Highlight-anchor override.
    pub accent: Option<Color>,
    /// Per-entry merge over the base palette's named map: a `Some`
    /// definition inserts or replaces the entry, a `None` removes it.
    pub named: std::collections::BTreeMap<String, Option<ThemeColor>>,
}

impl PalettePart {
    /// `true` when the part carries no override.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.paper.is_none() && self.ink.is_none() && self.accent.is_none() && self.named.is_empty()
    }

    /// Apply onto `palette`: set anchors win; named entries merge —
    /// `Some` inserts or replaces, `None` removes. A definition that
    /// references the name it replaces reads the palette's current
    /// definition: the self-reference is substituted before the entry
    /// is inserted, one level deep.
    pub fn apply(&self, palette: &mut Palette) {
        if let Some(c) = self.paper {
            palette.paper = c;
        }
        if let Some(c) = self.ink {
            palette.ink = c;
        }
        if let Some(c) = self.accent {
            palette.accent = c;
        }
        for (name, def) in &self.named {
            match def {
                Some(color) => {
                    let mut color = color.clone();
                    if let Some(base_def) = palette.named.get(name) {
                        substitute_named_self_reference(&mut color, name, base_def);
                    }
                    palette.named.insert(name.clone(), color);
                }
                None => {
                    palette.named.remove(name);
                }
            }
        }
    }

    /// The part that means "`self` layered over `base`": set anchors
    /// win, and named entries compose per entry — a removal in
    /// `self` wins over a definition in `base`, a definition over a
    /// removal redefines the entry.
    pub fn merged_over(&self, base: &Self) -> Self {
        let mut named = base.named.clone();
        for (name, def) in &self.named {
            named.insert(name.clone(), def.clone());
        }
        Self {
            paper: self.paper.or(base.paper),
            ink: self.ink.or(base.ink),
            accent: self.accent.or(base.accent),
            named,
        }
    }
}

/// Replace every `Named(name)` in `color` with `base_def` — the
/// self-reference rule: an entry naming the entry it replaces reads
/// the definition currently in place.
fn substitute_named_self_reference(color: &mut ThemeColor, name: &str, base_def: &ThemeColor) {
    match color {
        ThemeColor::Named(n) if n == name => *color = base_def.clone(),
        ThemeColor::Mix(a, b, _, _) => {
            substitute_named_self_reference(a, name, base_def);
            substitute_named_self_reference(b, name, base_def);
        }
        ThemeColor::Alpha(inner, _) => substitute_named_self_reference(inner, name, base_def),
        ThemeColor::Contrast(a, b) => {
            substitute_named_self_reference(a, name, base_def);
            substitute_named_self_reference(b, name, base_def);
        }
        _ => {}
    }
}

impl From<Palette> for PalettePart {
    /// A part that reproduces the palette exactly — every anchor set,
    /// every named entry carried as a `Some` definition.
    fn from(p: Palette) -> Self {
        Self {
            paper: Some(p.paper),
            ink: Some(p.ink),
            accent: Some(p.accent),
            named: p.named.into_iter().map(|(k, v)| (k, Some(v))).collect(),
        }
    }
}

/// A colour expressed in palette terms. Resolved to a concrete `Color`
/// at draw time against the effective theme's [`Palette`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ThemeColor {
    /// A concrete colour locked to its literal value regardless of
    /// palette.
    Fixed(Color),
    /// The palette's `paper` anchor.
    Paper,
    /// The palette's `ink` anchor.
    Ink,
    /// The palette's `accent` anchor.
    Accent,
    /// Linear interpolation between two `ThemeColor`s through the given
    /// [`ColorSpace`]. `t = 0` returns `a`, `t = 1` returns `b`.
    /// [`ThemeColor::mix`] builds this with [`ColorSpace::Srgb`], which is
    /// what addresses palette anchors by channel fraction (`mix(Paper,
    /// Ink, 0.08)` is grey92 against the default palette).
    Mix(Box<ThemeColor>, Box<ThemeColor>, f64, ColorSpace),
    /// Same colour, modulated alpha. `Alpha(inner, a)` multiplies the
    /// resolved colour's alpha channel by `a`.
    Alpha(Box<ThemeColor>, f32),
    /// A color looked up by name in the palette's [`Palette::named`]
    /// map at resolve time. Themes register their grey levels under
    /// names so every consumer shares one definition; users may add
    /// their own. An unknown name — or a reference cycle through other
    /// named colors — resolves to the palette's `ink`.
    Named(String),
    /// Whichever of the two colours contrasts more strongly with the
    /// backdrop the colour is resolved against — the larger absolute
    /// Oklab lightness difference wins, ties pick the first. Elements
    /// that know their own backdrop (a table cell's fill, a label's
    /// background) supply it through [`ThemeColor::resolve_against`];
    /// anywhere else the palette's `paper` is the backdrop.
    Contrast(Box<ThemeColor>, Box<ThemeColor>),
}

/// Depth cap on [`ThemeColor::Named`] resolution — a named color may
/// reference another named color, so a cycle would otherwise recurse
/// forever. Past the cap the reference resolves to `ink`, the same
/// fallback as an unknown name.
const MAX_NAMED_DEPTH: u8 = 8;

impl ThemeColor {
    /// Materialize a concrete `Color` against `palette`. Cheap — a
    /// few floating-point ops at worst. A [`ThemeColor::Contrast`]
    /// resolves against the palette's `paper`, the backdrop anything
    /// without a backdrop of its own sits on.
    pub fn resolve(&self, palette: &Palette) -> Color {
        self.resolve_at(palette, palette.paper, 0)
    }

    /// [`Self::resolve`] with an explicit backdrop for
    /// [`ThemeColor::Contrast`] — the colour behind whatever this
    /// colour paints, when the element knows it (a table cell's fill,
    /// a label's background).
    pub fn resolve_against(&self, palette: &Palette, bg: Color) -> Color {
        self.resolve_at(palette, bg, 0)
    }

    /// `true` when a [`ThemeColor::Contrast`] occurs anywhere in the
    /// tree, i.e. when the resolved colour depends on the backdrop —
    /// the signal callers use to decide between resolving once and
    /// resolving per element. A [`ThemeColor::Named`] reference reports
    /// `false` without looking the name up: a `Contrast` hiding behind
    /// one still resolves correctly per element, but callers keying
    /// per-element resolution off this signal will resolve it once,
    /// against the constant backdrop.
    pub fn needs_background(&self) -> bool {
        match self {
            ThemeColor::Contrast(_, _) => true,
            ThemeColor::Mix(a, b, _, _) => a.needs_background() || b.needs_background(),
            ThemeColor::Alpha(inner, _) => inner.needs_background(),
            ThemeColor::Fixed(_)
            | ThemeColor::Paper
            | ThemeColor::Ink
            | ThemeColor::Accent
            | ThemeColor::Named(_) => false,
        }
    }

    /// [`Self::resolve`] with a named-reference depth budget; see
    /// [`MAX_NAMED_DEPTH`]. `bg` is the backdrop a
    /// [`ThemeColor::Contrast`] measures itself against, threaded
    /// unchanged through the other variants.
    fn resolve_at(&self, palette: &Palette, bg: Color, depth: u8) -> Color {
        match self {
            ThemeColor::Fixed(c) => *c,
            ThemeColor::Paper => palette.paper,
            ThemeColor::Ink => palette.ink,
            ThemeColor::Accent => palette.accent,
            ThemeColor::Mix(a, b, t, space) => lerp_color(
                a.resolve_at(palette, bg, depth),
                b.resolve_at(palette, bg, depth),
                *t,
                *space,
            ),
            ThemeColor::Alpha(inner, a) => {
                let c = inner.resolve_at(palette, bg, depth);
                let [r, g, b, alpha] = c.components;
                Color::new([r, g, b, alpha * a])
            }
            ThemeColor::Named(name) => {
                if depth >= MAX_NAMED_DEPTH {
                    return palette.ink;
                }
                match palette.named.get(name) {
                    Some(c) => c.resolve_at(palette, bg, depth + 1),
                    None => palette.ink,
                }
            }
            ThemeColor::Contrast(a, b) => zygos::color::best_contrast(
                bg,
                a.resolve_at(palette, bg, depth),
                b.resolve_at(palette, bg, depth),
            ),
        }
    }

    /// Mix two `ThemeColor`s in sRGB — the space that makes `t` a channel
    /// fraction between the two anchors, so palette greys land on their
    /// nominal levels.
    #[inline]
    pub fn mix(a: ThemeColor, b: ThemeColor, t: f64) -> Self {
        ThemeColor::Mix(Box::new(a), Box::new(b), t, ColorSpace::Srgb)
    }

    /// Mix two `ThemeColor`s in an explicit space. Use for a perceptually
    /// even blend between two saturated anchors, where [`Self::mix`]'s
    /// channel arithmetic would read as a dip in lightness.
    #[inline]
    pub fn mix_in(a: ThemeColor, b: ThemeColor, t: f64, space: ColorSpace) -> Self {
        ThemeColor::Mix(Box::new(a), Box::new(b), t, space)
    }

    /// `ThemeColor::Alpha(inner, a)` constructor without the `Box::new`
    /// noise.
    #[inline]
    pub fn alpha(inner: ThemeColor, a: f32) -> Self {
        ThemeColor::Alpha(Box::new(inner), a)
    }

    /// Reference a named color in the palette's [`Palette::named`] map.
    #[inline]
    pub fn named(name: impl Into<String>) -> Self {
        ThemeColor::Named(name.into())
    }

    /// Pick between two colours by contrast with the resolve-time
    /// backdrop — `contrast(ThemeColor::Ink, ThemeColor::Paper)` keeps
    /// text legible across a light-to-dark scaled fill.
    #[inline]
    pub fn contrast(a: ThemeColor, b: ThemeColor) -> Self {
        ThemeColor::Contrast(Box::new(a), Box::new(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_addresses_palette_greys_by_channel_fraction() {
        // `mix(Paper, Ink, 0.08)` has to land on grey92 against the
        // default white-paper / black-ink palette — that's how the
        // built-in themes name ggplot2's anchor greys.
        let grey =
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.08).resolve(&Palette::default());
        for c in &grey.components[0..3] {
            assert!((c - 0.92).abs() < 1e-5, "expected grey92, got {grey:?}");
        }
    }

    /// A palette whose three anchors are primaries, so a resolved
    /// channel names which anchor it came from.
    fn primary_palette() -> Palette {
        Palette::new(rgb(1.0, 0.0, 0.0), rgb(0.0, 0.0, 1.0), rgb(0.0, 1.0, 0.0))
    }

    #[track_caller]
    fn assert_components(got: Color, want: [f32; 4]) {
        for (i, (g, w)) in got.components.iter().zip(want.iter()).enumerate() {
            assert!(
                (g - w).abs() < 1e-6,
                "component {i}: got {got:?}, want {want:?}"
            );
        }
    }

    #[test]
    fn a_mix_nested_in_a_mix_resolves_before_the_outer_blend() {
        // Half paper / half ink, then half of that toward ink again.
        let c = ThemeColor::mix(
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.5),
            ThemeColor::Ink,
            0.5,
        )
        .resolve(&Palette::default());
        assert_components(c, [0.25, 0.25, 0.25, 1.0]);
    }

    #[test]
    fn mixing_two_mixes_averages_their_resolved_colors() {
        let c = ThemeColor::mix(
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.25),
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.75),
            0.5,
        )
        .resolve(&Palette::default());
        assert_components(c, [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn nested_mixes_address_the_supplied_palette_anchors() {
        // Half paper (red) / half accent (green), then half toward ink
        // (blue).
        let c = ThemeColor::mix(
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Accent, 0.5),
            ThemeColor::Ink,
            0.5,
        )
        .resolve(&primary_palette());
        assert_components(c, [0.25, 0.25, 0.5, 1.0]);
    }

    #[test]
    fn nested_alphas_multiply_rather_than_replace() {
        let c = ThemeColor::alpha(ThemeColor::alpha(ThemeColor::Accent, 0.5), 0.5)
            .resolve(&primary_palette());
        assert_components(c, [0.0, 1.0, 0.0, 0.25]);
    }

    #[test]
    fn alpha_scales_a_fixed_colors_own_alpha() {
        let c = ThemeColor::alpha(ThemeColor::Fixed(Color::new([0.2, 0.4, 0.6, 0.5])), 0.5)
            .resolve(&Palette::default());
        assert_components(c, [0.2, 0.4, 0.6, 0.25]);
    }

    #[test]
    fn alpha_wrapping_a_mix_keeps_the_blended_channels() {
        let c = ThemeColor::alpha(
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.25),
            0.4,
        )
        .resolve(&Palette::default());
        assert_components(c, [0.75, 0.75, 0.75, 0.4]);
    }

    #[test]
    fn a_mix_interpolates_the_alpha_of_its_nested_operands() {
        let c = ThemeColor::mix(
            ThemeColor::alpha(ThemeColor::Paper, 0.0),
            ThemeColor::Paper,
            0.5,
        )
        .resolve(&Palette::default());
        assert_components(c, [1.0, 1.0, 1.0, 0.5]);
    }

    #[test]
    fn contrast_picks_the_more_distant_candidate_from_the_backdrop() {
        let tc = ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper);
        let palette = Palette::default();
        let dark = rgb(0.0, 0.0, 0.0);
        let light = rgb(1.0, 1.0, 1.0);
        assert_eq!(tc.resolve_against(&palette, dark), light);
        assert_eq!(tc.resolve_against(&palette, light), dark);
    }

    #[test]
    fn contrast_resolves_against_paper_without_a_backdrop() {
        // Default palette: white paper — ink wins.
        let tc = ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper);
        assert_eq!(tc.resolve(&Palette::default()), rgb(0.0, 0.0, 0.0));
    }

    #[test]
    fn contrast_candidates_resolve_palette_terms_first() {
        let tc = ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Accent);
        // Primary palette: red paper. Green accent (L≈0.87) is
        // further from red (L≈0.63) than blue ink (L≈0.45)? Decide by
        // the same helper the implementation uses, and pin the winner.
        let palette = primary_palette();
        let want = zygos::color::best_contrast(palette.paper, palette.ink, palette.accent);
        assert_eq!(tc.resolve(&palette), want);
    }

    #[test]
    fn a_contrast_nested_in_a_mix_sees_the_backdrop() {
        let palette = Palette::default();
        let dark = rgb(0.1, 0.1, 0.1);
        let c = ThemeColor::mix(
            ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper),
            ThemeColor::Ink,
            0.0,
        )
        .resolve_against(&palette, dark);
        // t = 0 returns the contrast pick untouched: paper against a
        // dark backdrop.
        assert_eq!(c, rgb(1.0, 1.0, 1.0));
    }

    #[test]
    fn needs_background_only_for_a_contrast_in_the_tree() {
        assert!(!ThemeColor::Ink.needs_background());
        assert!(!ThemeColor::named("grey50").needs_background());
        assert!(ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper).needs_background());
        assert!(ThemeColor::alpha(
            ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper),
            0.5
        )
        .needs_background());
        assert!(ThemeColor::mix(
            ThemeColor::Ink,
            ThemeColor::contrast(ThemeColor::Ink, ThemeColor::Paper),
            0.5,
        )
        .needs_background());
    }

    #[test]
    fn mix_defaults_to_srgb_and_mix_in_overrides_it() {
        assert!(matches!(
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.5),
            ThemeColor::Mix(_, _, _, ColorSpace::Srgb)
        ));
        let ok = ThemeColor::mix_in(ThemeColor::Paper, ThemeColor::Ink, 0.5, ColorSpace::Oklab);
        assert!(matches!(ok, ThemeColor::Mix(_, _, _, ColorSpace::Oklab)));
        let palette = Palette::default();
        assert_ne!(
            ok.resolve(&palette),
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.5).resolve(&palette)
        );
    }

    #[test]
    fn theme_color_resolves_palette_anchors() {
        let p = Palette::new(rgb(1.0, 0.0, 0.0), rgb(0.0, 1.0, 0.0), rgb(0.0, 0.0, 1.0));
        assert_eq!(ThemeColor::Paper.resolve(&p), p.paper);
        assert_eq!(ThemeColor::Ink.resolve(&p), p.ink);
        assert_eq!(ThemeColor::Accent.resolve(&p), p.accent);
    }

    #[test]
    fn named_colors_resolve_through_the_palette_map() {
        let mut p = Palette::default();
        // The default ramp: "panel" is the grey92 mix.
        let panel = ThemeColor::named("panel").resolve(&p);
        let grey92 = ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.08).resolve(&p);
        assert_eq!(panel, grey92);

        // Redefining the level moves every reference.
        p.set_named(
            "panel",
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.2),
        );
        let moved = ThemeColor::named("panel").resolve(&p);
        assert_eq!(
            moved,
            ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.2).resolve(&p)
        );

        // A named color may reference another named color.
        p.set_named("panel_border", ThemeColor::named("panel"));
        assert_eq!(ThemeColor::named("panel_border").resolve(&p), moved);

        // An unknown name resolves to ink.
        assert_eq!(ThemeColor::named("no_such_color").resolve(&p), p.ink);

        // A reference cycle terminates and resolves to ink.
        p.set_named("loop_a", ThemeColor::named("loop_b"));
        p.set_named("loop_b", ThemeColor::named("loop_a"));
        assert_eq!(ThemeColor::named("loop_a").resolve(&p), p.ink);
    }

    #[test]
    fn theme_color_mix_is_linear_in_t() {
        let p = Palette::new(rgb(0.0, 0.0, 0.0), rgb(1.0, 1.0, 1.0), rgb(0.0, 0.0, 0.0));
        let mid = ThemeColor::mix(ThemeColor::Paper, ThemeColor::Ink, 0.5).resolve(&p);
        let [r, g, b, _] = mid.components;
        assert!((r - 0.5).abs() < 1e-6);
        assert!((g - 0.5).abs() < 1e-6);
        assert!((b - 0.5).abs() < 1e-6);
    }
}
