//! The format's keyword tables: one `(word, value)` table per enum the
//! YAML spells as a bare word. The loader reads a word with [`lookup`]
//! and the exporter spells a value with [`word_of`], so a keyword has
//! exactly one definition and the two directions cannot drift apart.
//!
//! A value with several accepted spellings lists its canonical word
//! first — the one the exporter writes — followed by the aliases the
//! loader also accepts.

use std::sync::Arc;

use kurbo::{Cap, Join};
use zygos::color::ColorSpace;

use crate::font::GenericFamilyKind;
use crate::rich::length::StyleField;
use crate::rich::{Direction as TextDirection, RichTextSheetBase};
use crate::style::LinetypeStep;
use crate::theme::{
    AlignTo, Direction, FontStyle, FontWidth, HAlign, LengthAnchor, LineStyle, Rotation, Theme,
    TitleLocation, VAlign,
};

/// The value `word` names in `table`, if any.
pub(crate) fn lookup<T: Copy>(table: &[(&str, T)], word: &str) -> Option<T> {
    table.iter().find(|(w, _)| *w == word).map(|(_, v)| *v)
}

/// The canonical word for `value` in `table` — the first entry naming
/// it — or `None` when the table has no word for it.
pub(crate) fn word_of<T: PartialEq>(
    table: &[(&'static str, T)],
    value: &T,
) -> Option<&'static str> {
    table.iter().find(|(_, v)| v == value).map(|(w, _)| *w)
}

/// The canonical word for `value` in a table that names every value
/// of its type.
pub(crate) fn word<T: PartialEq>(table: &[(&'static str, T)], value: &T) -> &'static str {
    word_of(table, value).expect("the keyword table names every value of its type")
}

/// The words of `table`, joined for an "expected …" message.
pub(crate) fn expected(table: &[(&str, impl Sized)]) -> String {
    let names: Vec<&str> = table.iter().map(|(w, _)| *w).collect();
    names.join(", ")
}

/// A built-in theme variant's constructor.
type BuildTheme = fn() -> Theme;

/// The built-in theme variants an `extends` names directly.
pub(crate) const BUILTIN_THEMES: &[(&str, BuildTheme)] = &[
    ("default", Theme::default),
    ("dark", Theme::dark),
    ("minimal", Theme::minimal),
    ("classic", Theme::classic),
    ("bw", Theme::bw),
    ("void", Theme::void),
];

/// Horizontal alignment: `start | center | end | justify`.
pub(crate) const HALIGN_WORDS: &[(&str, HAlign)] = &[
    ("start", HAlign::Start),
    ("center", HAlign::Center),
    ("end", HAlign::End),
    ("justify", HAlign::Justify),
];

/// Vertical alignment: `top | middle | baseline | bottom`.
pub(crate) const VALIGN_WORDS: &[(&str, VAlign)] = &[
    ("top", VAlign::Top),
    ("middle", VAlign::Middle),
    ("baseline", VAlign::Baseline),
    ("bottom", VAlign::Bottom),
];

/// Stroke caps: `butt | round | square`.
pub(crate) const CAP_WORDS: &[(&str, Cap)] = &[
    ("butt", Cap::Butt),
    ("round", Cap::Round),
    ("square", Cap::Square),
];

/// Stroke joins: `miter | round | bevel`.
pub(crate) const JOIN_WORDS: &[(&str, Join)] = &[
    ("miter", Join::Miter),
    ("round", Join::Round),
    ("bevel", Join::Bevel),
];

/// Line styles: `single | double`.
pub(crate) const LINE_STYLE_WORDS: &[(&str, LineStyle)] =
    &[("single", LineStyle::Single), ("double", LineStyle::Double)];

/// Axis title / label placement: `outside | inside`.
pub(crate) const TITLE_LOCATION_WORDS: &[(&str, TitleLocation)] = &[
    ("outside", TitleLocation::Outside),
    ("inside", TitleLocation::Inside),
];

/// Title alignment reference: `panel | edge`.
pub(crate) const ALIGN_TO_WORDS: &[(&str, AlignTo)] =
    &[("panel", AlignTo::Panel), ("edge", AlignTo::Edge)];

/// Legend flow: `auto | horizontal | vertical`.
pub(crate) const DIRECTION_WORDS: &[(&str, Direction)] = &[
    ("auto", Direction::Auto),
    ("horizontal", Direction::Horizontal),
    ("vertical", Direction::Vertical),
];

/// Rich-text paragraph direction: `auto | ltr | rtl`.
pub(crate) const TEXT_DIRECTION_WORDS: &[(&str, TextDirection)] = &[
    ("auto", TextDirection::Auto),
    ("ltr", TextDirection::Ltr),
    ("rtl", TextDirection::Rtl),
];

/// The rich-text sheet a `rich_text` section builds on:
/// `inherit | default | empty`.
pub(crate) const SHEET_BASE_WORDS: &[(&str, RichTextSheetBase)] = &[
    ("inherit", RichTextSheetBase::Inherit),
    ("default", RichTextSheetBase::Default),
    ("empty", RichTextSheetBase::Empty),
];

/// The `StyleDelta` field names a `skip_inherit` list takes, in the
/// order the exporter lists them.
pub(crate) const STYLE_FIELD_WORDS: &[(&str, StyleField)] = &[
    ("family", StyleField::Family),
    ("weight", StyleField::Weight),
    ("italic", StyleField::Italic),
    ("width", StyleField::Width),
    ("size", StyleField::Size),
    ("color", StyleField::Color),
    ("tracking", StyleField::Tracking),
    ("underline", StyleField::Underline),
    ("strikethrough", StyleField::Strikethrough),
    ("baseline", StyleField::Baseline),
    ("text_stroke", StyleField::TextStroke),
    ("text_stroke_width", StyleField::TextStrokeWidth),
    ("lineheight", StyleField::LineHeight),
    ("align", StyleField::Align),
    ("indent", StyleField::Indent),
    ("hanging", StyleField::Hanging),
    ("margin", StyleField::Margin),
    ("padding", StyleField::Padding),
    ("background", StyleField::Background),
    ("border_color", StyleField::BorderColor),
    ("border_width", StyleField::BorderWidth),
    ("border_radius", StyleField::BorderRadius),
    ("bullet", StyleField::Bullet),
];

/// The CSS weight names for the nine standard weights, canonical
/// spelling first; any other weight spells as its number.
pub(crate) const FONT_WEIGHT_WORDS: &[(&str, u16)] = &[
    ("thin", 100),
    ("hairline", 100),
    ("extra_light", 200),
    ("extra-light", 200),
    ("ultra_light", 200),
    ("ultra-light", 200),
    ("light", 300),
    ("regular", 400),
    ("normal", 400),
    ("medium", 500),
    ("semibold", 600),
    ("semi_bold", 600),
    ("semi-bold", 600),
    ("demi_bold", 600),
    ("demi-bold", 600),
    ("bold", 700),
    ("extra_bold", 800),
    ("extra-bold", 800),
    ("ultra_bold", 800),
    ("ultra-bold", 800),
    ("black", 900),
    ("heavy", 900),
];

/// Font widths by name, underscore spelling first with the CSS hyphen
/// spelling as an alias.
pub(crate) const FONT_WIDTH_WORDS: &[(&str, FontWidth)] = &[
    ("ultra_condensed", FontWidth::UltraCondensed),
    ("ultra-condensed", FontWidth::UltraCondensed),
    ("extra_condensed", FontWidth::ExtraCondensed),
    ("extra-condensed", FontWidth::ExtraCondensed),
    ("condensed", FontWidth::Condensed),
    ("semi_condensed", FontWidth::SemiCondensed),
    ("semi-condensed", FontWidth::SemiCondensed),
    ("normal", FontWidth::Normal),
    ("semi_expanded", FontWidth::SemiExpanded),
    ("semi-expanded", FontWidth::SemiExpanded),
    ("expanded", FontWidth::Expanded),
    ("extra_expanded", FontWidth::ExtraExpanded),
    ("extra-expanded", FontWidth::ExtraExpanded),
    ("ultra_expanded", FontWidth::UltraExpanded),
    ("ultra-expanded", FontWidth::UltraExpanded),
];

/// Font widths by CSS `font-stretch` percentage.
pub(crate) const FONT_WIDTH_PERCENTAGES: &[(f64, FontWidth)] = &[
    (50.0, FontWidth::UltraCondensed),
    (62.5, FontWidth::ExtraCondensed),
    (75.0, FontWidth::Condensed),
    (87.5, FontWidth::SemiCondensed),
    (100.0, FontWidth::Normal),
    (112.5, FontWidth::SemiExpanded),
    (125.0, FontWidth::Expanded),
    (150.0, FontWidth::ExtraExpanded),
    (200.0, FontWidth::UltraExpanded),
];

/// The upright and italic font styles by name. An oblique style spells
/// as `{ oblique: <angle> }`; the bare word `oblique` is accepted on
/// load as shorthand for [`OBLIQUE_DEFAULT_DEGREES`].
pub(crate) const FONT_STYLE_WORDS: &[(&str, FontStyle)] =
    &[("normal", FontStyle::Normal), ("italic", FontStyle::Italic)];

/// The slant the bare `oblique` style word stands for, in degrees.
pub(crate) const OBLIQUE_DEFAULT_DEGREES: f32 = 14.0;

/// Generic font-family categories, matched case-insensitively on load;
/// canonical spelling first.
pub(crate) const GENERIC_FAMILY_WORDS: &[(&str, GenericFamilyKind)] = &[
    ("serif", GenericFamilyKind::Serif),
    ("sans-serif", GenericFamilyKind::SansSerif),
    ("sans", GenericFamilyKind::SansSerif),
    ("mono", GenericFamilyKind::Mono),
    ("monospace", GenericFamilyKind::Mono),
    ("cursive", GenericFamilyKind::Cursive),
    ("fantasy", GenericFamilyKind::Fantasy),
    ("system-ui", GenericFamilyKind::SystemUi),
    ("system_ui", GenericFamilyKind::SystemUi),
];

/// The text-rotation keywords; any other rotation spells as an angle.
pub(crate) const ROTATION_WORDS: &[(&str, Rotation)] =
    &[("along", Rotation::Along), ("across", Rotation::Across)];

/// The root anchors a length expression references.
pub(crate) const ANCHOR_WORDS: &[(&str, LengthAnchor)] = &[
    ("text.size", LengthAnchor::TextSize),
    ("text.lineheight", LengthAnchor::TextLineheight),
    ("line.width", LengthAnchor::LineWidth),
];

/// The interpolation spaces a `mix(…)` names; `srgb` is the default
/// when the argument is omitted.
pub(crate) const COLOR_SPACE_WORDS: &[(&str, ColorSpace)] =
    &[("srgb", ColorSpace::Srgb), ("oklab", ColorSpace::Oklab)];

/// `morphology:` operators.
pub(crate) const MORPHOLOGY_WORDS: &[(&str, crate::filter::MorphologyOperator)] = &[
    ("dilate", crate::filter::MorphologyOperator::Dilate),
    ("erode", crate::filter::MorphologyOperator::Erode),
];

/// `turbulence:` kinds.
pub(crate) const TURBULENCE_WORDS: &[(&str, crate::filter::TurbulenceKind)] = &[
    ("fractal-noise", crate::filter::TurbulenceKind::FractalNoise),
    ("turbulence", crate::filter::TurbulenceKind::Turbulence),
];

/// `blend:` modes, the CSS blend-mode keyword set.
pub(crate) const BLEND_KEYWORD_WORDS: &[(&str, crate::filter::BlendKeyword)] = &[
    ("normal", crate::filter::BlendKeyword::Normal),
    ("multiply", crate::filter::BlendKeyword::Multiply),
    ("screen", crate::filter::BlendKeyword::Screen),
    ("overlay", crate::filter::BlendKeyword::Overlay),
    ("darken", crate::filter::BlendKeyword::Darken),
    ("lighten", crate::filter::BlendKeyword::Lighten),
    ("color-dodge", crate::filter::BlendKeyword::ColorDodge),
    ("color-burn", crate::filter::BlendKeyword::ColorBurn),
    ("hard-light", crate::filter::BlendKeyword::HardLight),
    ("soft-light", crate::filter::BlendKeyword::SoftLight),
    ("difference", crate::filter::BlendKeyword::Difference),
    ("exclusion", crate::filter::BlendKeyword::Exclusion),
    ("hue", crate::filter::BlendKeyword::Hue),
    ("saturation", crate::filter::BlendKeyword::Saturation),
    ("color", crate::filter::BlendKeyword::Color),
    ("luminosity", crate::filter::BlendKeyword::Luminosity),
];

/// `composite:` operators, minus `arithmetic` (which takes parameters
/// and is parsed separately).
pub(crate) const COMPOSITE_WORDS: &[(&str, crate::filter::CompositeOperator)] = &[
    ("over", crate::filter::CompositeOperator::Over),
    ("in", crate::filter::CompositeOperator::In),
    ("out", crate::filter::CompositeOperator::Out),
    ("atop", crate::filter::CompositeOperator::Atop),
    ("xor", crate::filter::CompositeOperator::Xor),
];

/// Channel selectors for `displacement-map`.
pub(crate) const CHANNEL_WORDS: &[(&str, crate::filter::ChannelSelector)] = &[
    ("r", crate::filter::ChannelSelector::R),
    ("g", crate::filter::ChannelSelector::G),
    ("b", crate::filter::ChannelSelector::B),
    ("a", crate::filter::ChannelSelector::A),
];

/// A named dash pattern's constructor.
type BuildLinetype = fn() -> Arc<[LinetypeStep]>;

/// The named dash patterns, by constructor.
pub(crate) const LINETYPE_WORDS: &[(&str, BuildLinetype)] = &[
    ("solid", crate::style::solid),
    ("dashed", crate::style::dashed),
    ("dotted", crate::style::dotted),
    ("dashdot", crate::style::dashdot),
];

/// The named-pattern word for `steps`, when it matches one.
pub(crate) fn linetype_word(steps: &[LinetypeStep]) -> Option<&'static str> {
    LINETYPE_WORDS
        .iter()
        .find(|(_, build)| build().as_ref() == steps)
        .map(|(w, _)| *w)
}
