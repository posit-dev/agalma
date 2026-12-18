//! Synthesising a [`Theme`] from a `_brand.yml` document (feature
//! `brand`).
//!
//! [brand.yml](https://posit-dev.github.io/brand-yml/) is a Posit
//! format for brand identity: a named color palette with semantic
//! slots (`primary`, `success`, …, `foreground`, `background`) and a
//! typography section (`base`, `headings`, `monospace*`, `link`).
//! [`Brand::from_yaml_str`] parses a document; [`Brand::theme`] /
//! [`Brand::theme_dark`] synthesise a complete theme over
//! [`Theme::default`], and [`Brand::theme_part`] exposes the same
//! mapping as a sparse [`ThemePart`] for merging over any base.
//!
//! The mapping leans on the palette mechanics rather than restating
//! elements: `background` / `foreground` become the `paper` / `ink`
//! anchors and `accent` (falling back to `primary`) the `accent`
//! anchor, so every chrome color — grids, ticks, captions, table
//! rules — re-resolves through the default theme's named ramp, the
//! same trick the brand.yml package's ggplot2 theme spells out as
//! explicit foreground/background blends. Brand palette entries and
//! the semantic slots register as [`Palette::named`](crate::Palette)
//! colors, so theme
//! elements can address e.g. `ThemeColor::named("primary")`.
//!
//! Typography lands on the root elements: `base` on [`Theme::text`],
//! `headings` on `title` / `subtitle`, and `monospace` /
//! `monospace-inline` / `monospace-block` / `link` on the rich-text
//! sheet's `code` / `code_block` / `link` selectors. Each slot takes
//! the full options mapping (`family`, `weight`, `size`, …) or the
//! format's shorthand, a bare family string (`base: Nunito Sans`).
//! Relative sizes (`em` / `rem` / `%`) on `base.size` resolve against
//! [`DEFAULT_TEXT_SIZE_PT`]; on
//! any other slot they become a multiplier on the base size.
//!
//! File discovery — noticing a `_brand.yml` in the project root — is
//! the consumer's concern; this module parses strings and reads
//! explicit paths only. `meta`, `logo` and `defaults` sections do not
//! bear on the theme tree and are ignored (the brand name is kept on
//! [`Brand::name`]). The `typography.fonts` source list doesn't bear
//! on the theme either — it declares where faces come from — so it is
//! surfaced as parsed data on [`Brand::fonts`] for the consumer's
//! shaper to register.

use std::collections::BTreeMap;
use std::fmt;

use serde_yaml::Value;

use crate::css::css_color;
use crate::font::{FontFamilyEntry, FontStyle, FontWeight, GenericFamilyKind};
use crate::length::{Length, DEFAULT_TEXT_SIZE_PT};
use crate::palette::{Color, PalettePart, ThemeColor};
use crate::rich::length::{LengthSpec, LineHeightSpec};
use crate::rich::style::StyleDelta;
use crate::rich::{RichTextSheetBase, RichTextSheetPart};
use crate::theme::element::{Element, TextElement, TextElementPart};
use crate::theme::font::FontSpec;
use crate::theme::{Theme, ThemePart};

/// The semantic color slots of a `_brand.yml` `color` section, in
/// lookup order. `foreground` / `background` anchor the palette; the
/// rest register as named colors.
const SEMANTIC_COLORS: [&str; 11] = [
    "foreground",
    "background",
    "primary",
    "secondary",
    "tertiary",
    "success",
    "info",
    "warning",
    "danger",
    "light",
    "dark",
];

/// Which branch of a `{light, dark}` color value to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrandMode {
    /// The `light` branch (falling back to `dark` when only that is
    /// given). Default.
    #[default]
    Light,
    /// The `dark` branch (falling back to `light` when only that is
    /// given).
    Dark,
}

/// A parsed `_brand.yml` document. Construct with
/// [`Brand::from_yaml_str`] / [`Brand::from_yaml_file`].
#[derive(Debug, Clone, PartialEq)]
pub struct Brand {
    /// `meta.name`, when the document carries one as a string.
    pub name: Option<String>,
    /// The `typography.fonts` list: where the brand's faces come
    /// from. Registration — downloading from the foundry, reading the
    /// files, feeding the shaper — is the consumer's concern; this is
    /// the parsed declaration.
    pub fonts: Vec<BrandFont>,
    color: ColorSection,
    typography: TypographySection,
}

/// One entry of the `typography.fonts` list: a family plus where to
/// get it and which cuts to register.
#[derive(Debug, Clone, PartialEq)]
pub struct BrandFont {
    /// The family name, matching the foundry's spelling.
    pub family: String,
    /// Where the faces come from.
    pub source: BrandFontSource,
    /// The weights to include. Filled with the format's default,
    /// `[400, 700]`, when the entry doesn't say.
    pub weight: Vec<FontWeight>,
    /// The styles to include. Filled with the format's default,
    /// `[normal]`, when the entry doesn't say. A schema `oblique`
    /// carries no angle; it reads as [`FontStyle::Oblique`] at the
    /// CSS default slant of 14°.
    pub style: Vec<FontStyle>,
    /// The CSS `font-display` method. `None` means the format's
    /// default, `swap`.
    pub display: Option<FontDisplay>,
    /// The font files of a [`BrandFontSource::File`] entry; empty for
    /// foundry sources. Local paths are relative to the `_brand.yml`
    /// file; online paths are complete URLs.
    pub files: Vec<BrandFontFile>,
}

/// One file of a [`BrandFontSource::File`] font entry.
#[derive(Debug, Clone, PartialEq)]
pub struct BrandFontFile {
    /// Local path (relative to the `_brand.yml` file) or URL.
    pub path: String,
    /// The weight this file provides, when the entry says.
    pub weight: Option<FontWeight>,
    /// The style this file provides, when the entry says.
    pub style: Option<FontStyle>,
}

/// Where a brand font's faces come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrandFontSource {
    /// Google Fonts.
    Google,
    /// fonts.bunny.net.
    Bunny,
    /// Files given directly, locally or by URL — see
    /// [`BrandFont::files`].
    File,
    /// A locally-installed family; the end user is responsible for
    /// having it.
    System,
    /// No `source` given — the format leaves the default to the
    /// consumer's context.
    Unspecified,
}

/// The CSS `font-display` method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontDisplay {
    /// `auto` — the browser's default.
    Auto,
    /// `block` — a short invisible period, then swap.
    Block,
    /// `swap` — fallback immediately, swap when ready. The format's
    /// default.
    Swap,
    /// `fallback` — a very short block period, a short swap period.
    Fallback,
    /// `optional` — like `fallback`, with the option to keep the
    /// fallback.
    Optional,
}

/// Errors from parsing a `_brand.yml` document or mapping it onto a
/// theme.
#[derive(Debug)]
pub enum BrandError {
    /// The source is not well-formed YAML.
    Yaml(serde_yaml::Error),
    /// A file read failed.
    Io(std::io::Error),
    /// A field has the wrong shape — `path` locates it
    /// (`color.palette.orange`), `expected` describes the shape.
    Type {
        /// Dotted path of the offending field.
        path: String,
        /// What the field should have been.
        expected: &'static str,
    },
    /// A color string parses as neither a reference nor a literal
    /// color.
    InvalidColor {
        /// Dotted path of the offending field.
        path: String,
        /// The unparseable value.
        value: String,
    },
    /// A color reference chain loops back on itself.
    CyclicColor {
        /// Dotted path of the field where the cycle was detected.
        path: String,
        /// The name that closes the loop.
        name: String,
    },
    /// A size string carries no recognisable unit or number.
    InvalidSize {
        /// Dotted path of the offending field.
        path: String,
        /// The unparseable value.
        value: String,
    },
    /// A weight is neither a known name nor a number in `1..=1000`.
    InvalidWeight {
        /// Dotted path of the offending field.
        path: String,
        /// The unparseable value.
        value: String,
    },
}

impl fmt::Display for BrandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrandError::Yaml(e) => write!(f, "invalid YAML: {e}"),
            BrandError::Io(e) => write!(f, "could not read brand file: {e}"),
            BrandError::Type { path, expected } => {
                write!(f, "`{path}` should be {expected}")
            }
            BrandError::InvalidColor { path, value } => write!(
                f,
                "`{path}`: `{value}` is neither a color nor a known color reference"
            ),
            BrandError::CyclicColor { path, name } => {
                write!(f, "`{path}`: color reference cycle through `{name}`")
            }
            BrandError::InvalidSize { path, value } => {
                write!(
                    f,
                    "`{path}`: `{value}` is not a size (pt / px / em / rem / %)"
                )
            }
            BrandError::InvalidWeight { path, value } => write!(
                f,
                "`{path}`: `{value}` is not a font weight (a name like `bold` or 1..=1000)"
            ),
        }
    }
}

impl std::error::Error for BrandError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            BrandError::Yaml(e) => Some(e),
            BrandError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<serde_yaml::Error> for BrandError {
    fn from(e: serde_yaml::Error) -> Self {
        BrandError::Yaml(e)
    }
}

impl From<std::io::Error> for BrandError {
    fn from(e: std::io::Error) -> Self {
        BrandError::Io(e)
    }
}

impl Brand {
    /// Parse a `_brand.yml` document from its source text.
    pub fn from_yaml_str(source: &str) -> Result<Self, BrandError> {
        let value: Value = serde_yaml::from_str(source)?;
        let root = value.as_mapping();

        let name = root
            .and_then(|m| m.get("meta"))
            .and_then(Value::as_mapping)
            .and_then(|m| m.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string);

        let color = match root.and_then(|m| m.get("color")) {
            None => ColorSection::default(),
            Some(v) => parse_color_section(v)?,
        };
        let typography = match root.and_then(|m| m.get("typography")) {
            None => TypographySection::default(),
            Some(v) => parse_typography_section(v)?,
        };
        Ok(Brand {
            name,
            fonts: typography.fonts.clone(),
            color,
            typography,
        })
    }

    /// Parse a `_brand.yml` document from an explicit path. Discovery
    /// (walking up from a project root) is the consumer's concern.
    pub fn from_yaml_file(path: impl AsRef<std::path::Path>) -> Result<Self, BrandError> {
        let source = std::fs::read_to_string(path)?;
        Self::from_yaml_str(&source)
    }

    /// A complete theme over [`Theme::default`], taking the `light`
    /// branch of every `{light, dark}` color.
    pub fn theme(&self) -> Theme {
        Theme::default().merge(&self.theme_part(BrandMode::Light))
    }

    /// A complete theme over [`Theme::default`], taking the `dark`
    /// branch of every `{light, dark}` color.
    pub fn theme_dark(&self) -> Theme {
        Theme::default().merge(&self.theme_part(BrandMode::Dark))
    }

    /// The brand mapping as a sparse override: palette anchors and
    /// named colors, root text / title / subtitle typography, and the
    /// rich-text `code` / `code_block` / `link` selector overlays.
    /// Merge over any base with [`Theme::merge`].
    pub fn theme_part(&self, mode: BrandMode) -> ThemePart {
        ThemePart {
            palette: Some(self.palette_part(mode)),
            text: self.text_part(mode),
            title: self.title_part(mode),
            subtitle: self.title_part(mode),
            rich_text: self.rich_text_part(mode),
            ..ThemePart::default()
        }
    }

    /// Palette anchors from `background` / `foreground` /
    /// `accent` (falling back to `primary`), and every brand color —
    /// palette entries and semantic slots alike — registered by name.
    /// Semantic slots that reference another brand color stay live
    /// [`ThemeColor::Named`] references; literals are `Fixed`.
    fn palette_part(&self, mode: BrandMode) -> PalettePart {
        let mut named = BTreeMap::new();
        for (name, value) in &self.color.palette {
            if let Ok(color) = self.color.resolve(value, mode) {
                named.insert(name.clone(), Some(ThemeColor::Fixed(color)));
            }
        }
        for (slot, value) in self.color.slots() {
            let Some(value) = value.pick(mode) else {
                continue;
            };
            if self.color.is_reference(value) {
                named.insert(slot.to_string(), Some(ThemeColor::named(value)));
            } else if let Some(color) = parse_color(value) {
                named.insert(slot.to_string(), Some(ThemeColor::Fixed(color)));
            }
        }
        let anchor = |name: &str| -> Option<Color> {
            self.color
                .slot(name)
                .and_then(|v| v.pick(mode))
                .and_then(|v| self.color.resolve(v, mode).ok())
        };
        PalettePart {
            paper: anchor("background"),
            ink: anchor("foreground"),
            accent: anchor("accent").or_else(|| anchor("primary")),
            named,
        }
    }

    /// `typography.base` onto the root text element.
    fn text_part(&self, mode: BrandMode) -> Option<TextElementPart> {
        let base = self.typography.base.as_ref()?;
        let text = TextElement {
            font: FontSpec {
                family: base.family.as_deref().map(parse_family_chain),
                weight: base.weight,
                style: base.style,
                ..FontSpec::default()
            },
            size_pt: base.size.map(|s| s.resolve_against(DEFAULT_TEXT_SIZE_PT)),
            lineheight: base.lineheight.map(LineHeight::to_length),
            color: base.color.as_ref().map(|c| self.color.theme_color(c, mode)),
            ..TextElement::default()
        };
        Some(TextElementPart {
            value: text,
            clears: Vec::new(),
        })
    }

    /// `typography.headings` onto a heading slot (`title` /
    /// `subtitle`).
    fn title_part(&self, mode: BrandMode) -> Option<Element<TextElementPart>> {
        let headings = self.typography.headings.as_ref()?;
        let text = TextElement {
            font: FontSpec {
                family: headings.family.as_deref().map(parse_family_chain),
                weight: headings.weight,
                style: headings.style,
                ..FontSpec::default()
            },
            lineheight: headings.lineheight.map(LineHeight::to_length),
            color: headings
                .color
                .as_ref()
                .map(|c| self.color.theme_color(c, mode)),
            ..TextElement::default()
        };
        Some(Element::Set(TextElementPart {
            value: text,
            clears: Vec::new(),
        }))
    }

    /// `monospace` / `monospace-inline` / `monospace-block` / `link`
    /// onto the rich-text sheet's selectors.
    fn rich_text_part(&self, mode: BrandMode) -> Option<RichTextSheetPart> {
        let mut entries = std::collections::HashMap::new();
        if let Some(mono) = &self.typography.monospace {
            entries.insert("code".to_string(), Some(mono.delta()));
            entries.insert("code_block".to_string(), Some(mono.delta()));
        }
        if let Some(inline) = &self.typography.monospace_inline {
            let mut delta = inline.delta();
            if let Some(color) = &inline.color {
                delta.color = Some(self.color.theme_color(color, mode));
            }
            if let Some(bg) = &inline.background_color {
                delta.background = Some(self.color.theme_color(bg, mode));
            }
            entries
                .entry("code".to_string())
                .and_modify(|d: &mut Option<StyleDelta>| {
                    *d = Some(d.take().unwrap_or_default().overlay(&delta));
                })
                .or_insert(Some(delta));
        }
        if let Some(block) = &self.typography.monospace_block {
            let mut delta = block.delta();
            if let Some(color) = &block.color {
                delta.color = Some(self.color.theme_color(color, mode));
            }
            if let Some(bg) = &block.background_color {
                delta.background = Some(self.color.theme_color(bg, mode));
            }
            if let Some(lh) = block.lineheight {
                delta.lineheight = Some(lh.to_spec());
            }
            entries
                .entry("code_block".to_string())
                .and_modify(|d: &mut Option<StyleDelta>| {
                    *d = Some(d.take().unwrap_or_default().overlay(&delta));
                })
                .or_insert(Some(delta));
        }
        if let Some(link) = &self.typography.link {
            let mut delta = link.delta();
            if let Some(color) = &link.color {
                delta.color = Some(self.color.theme_color(color, mode));
            }
            if let Some(bg) = &link.background_color {
                delta.background = Some(self.color.theme_color(bg, mode));
            }
            entries.insert("link".to_string(), Some(delta));
        }
        if entries.is_empty() {
            return None;
        }
        Some(RichTextSheetPart {
            base: RichTextSheetBase::Inherit,
            entries,
        })
    }
}

// ─── Color section ──────────────────────────────────────────────────────────

/// A color value as written: one string, or a `{light, dark}` pair.
#[derive(Debug, Clone, PartialEq)]
enum ColorValue {
    Single(String),
    LightDark {
        light: Option<String>,
        dark: Option<String>,
    },
}

impl ColorValue {
    /// The branch for `mode`, falling back to the other branch when
    /// only that is given.
    fn pick(&self, mode: BrandMode) -> Option<&str> {
        match self {
            ColorValue::Single(s) => Some(s),
            ColorValue::LightDark { light, dark } => match mode {
                BrandMode::Light => light.as_deref().or(dark.as_deref()),
                BrandMode::Dark => dark.as_deref().or(light.as_deref()),
            },
        }
    }
}

/// The parsed `color` section: the named palette plus the semantic
/// slots.
#[derive(Debug, Clone, Default, PartialEq)]
struct ColorSection {
    palette: BTreeMap<String, String>,
    slots: BTreeMap<String, ColorValue>,
}

impl ColorSection {
    /// Iterate the semantic slots that are set.
    fn slots(&self) -> impl Iterator<Item = (&str, &ColorValue)> {
        self.slots.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// A semantic slot's value by name, including `accent`, which the
    /// format doesn't define but the palette anchor mapping reads
    /// (falling back to `primary`).
    fn slot(&self, name: &str) -> Option<&ColorValue> {
        self.slots.get(name)
    }

    /// True when `value` names another brand color — a semantic slot
    /// or a palette entry — rather than a literal color string.
    fn is_reference(&self, value: &str) -> bool {
        self.slots.contains_key(value) || self.palette.contains_key(value)
    }

    /// Resolve a color string to a concrete [`Color`]: brand
    /// references first (semantic slots, then palette entries), then
    /// literal color syntax. Reference chains are followed with cycle
    /// detection.
    fn resolve(&self, value: &str, mode: BrandMode) -> Result<Color, BrandError> {
        self.resolve_at(value, mode, &mut Vec::new())
    }

    fn resolve_at(
        &self,
        value: &str,
        mode: BrandMode,
        visited: &mut Vec<String>,
    ) -> Result<Color, BrandError> {
        let value = value.trim();
        if let Some(slot) = self.slots.get(value) {
            return self.resolve_reference(value, slot, mode, visited);
        }
        if let Some(entry) = self.palette.get(value) {
            let entry = entry.clone();
            return self.resolve_reference(value, &ColorValue::Single(entry), mode, visited);
        }
        parse_color(value).ok_or_else(|| BrandError::InvalidColor {
            path: format!("color.{value}"),
            value: value.to_string(),
        })
    }

    fn resolve_reference(
        &self,
        name: &str,
        target: &ColorValue,
        mode: BrandMode,
        visited: &mut Vec<String>,
    ) -> Result<Color, BrandError> {
        if visited.iter().any(|v| v == name) {
            return Err(BrandError::CyclicColor {
                path: format!("color.{name}"),
                name: name.to_string(),
            });
        }
        let Some(picked) = target.pick(mode) else {
            return Err(BrandError::InvalidColor {
                path: format!("color.{name}"),
                value: name.to_string(),
            });
        };
        let picked = picked.to_string();
        visited.push(name.to_string());
        let out = self.resolve_at(&picked, mode, visited);
        visited.pop();
        out
    }

    /// A color string as a [`ThemeColor`]: a live [`ThemeColor::Named`]
    /// reference when it names a brand color, `Fixed` otherwise.
    /// Unresolvable literals fall back to `Fixed` black-ish ink —
    /// resolution against the palette yields `ink` for unknown names.
    fn theme_color(&self, value: &ColorValue, mode: BrandMode) -> ThemeColor {
        let Some(value) = value.pick(mode) else {
            return ThemeColor::Ink;
        };
        if self.is_reference(value) {
            ThemeColor::named(value)
        } else {
            match parse_color(value) {
                Some(color) => ThemeColor::Fixed(color),
                None => ThemeColor::Ink,
            }
        }
    }
}

fn parse_color_section(value: &Value) -> Result<ColorSection, BrandError> {
    let map = value.as_mapping().ok_or(BrandError::Type {
        path: "color".to_string(),
        expected: "a mapping",
    })?;
    let mut section = ColorSection::default();
    for (key, value) in map {
        let Some(key) = key.as_str() else { continue };
        if key == "palette" {
            let palette = value.as_mapping().ok_or(BrandError::Type {
                path: "color.palette".to_string(),
                expected: "a mapping of names to colors",
            })?;
            for (name, color) in palette {
                let (Some(name), Some(color)) = (name.as_str(), color.as_str()) else {
                    return Err(BrandError::Type {
                        path: "color.palette".to_string(),
                        expected: "string names mapping to color strings",
                    });
                };
                section.palette.insert(name.to_string(), color.to_string());
            }
        } else if SEMANTIC_COLORS.contains(&key) || key == "accent" {
            let path = format!("color.{key}");
            section
                .slots
                .insert(key.to_string(), parse_color_value(value, &path)?);
        }
    }
    Ok(section)
}

fn parse_color_value(value: &Value, path: &str) -> Result<ColorValue, BrandError> {
    if let Some(s) = value.as_str() {
        return Ok(ColorValue::Single(s.to_string()));
    }
    if let Some(m) = value.as_mapping() {
        let branch = |name: &str| -> Result<Option<String>, BrandError> {
            match m.get(name) {
                None => Ok(None),
                Some(v) => match v.as_str() {
                    Some(s) => Ok(Some(s.to_string())),
                    None => Err(BrandError::Type {
                        path: format!("{path}.{name}"),
                        expected: "a color string",
                    }),
                },
            }
        };
        return Ok(ColorValue::LightDark {
            light: branch("light")?,
            dark: branch("dark")?,
        });
    }
    Err(BrandError::Type {
        path: path.to_string(),
        expected: "a color string or a {light, dark} mapping",
    })
}

// ─── Typography section ─────────────────────────────────────────────────────

/// A size as written, before its unit is interpreted against a slot.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Size {
    /// Points, or a unitless number read as points.
    Pt(f64),
    /// CSS pixels — 0.75pt each.
    Px(f64),
    /// A relative multiple (`em` / `rem` / `%` already normalised to
    /// a multiplier).
    Rel(f64),
}

impl Size {
    /// Interpret for `base.size`: relative units resolve against
    /// `parent_pt`, everything else is absolute.
    fn resolve_against(self, parent_pt: f64) -> Length {
        match self {
            Size::Pt(v) => Length::Abs(v),
            Size::Px(v) => Length::Abs(v * 0.75),
            Size::Rel(m) => Length::Abs(parent_pt * m),
        }
    }

    /// Interpret for a non-base slot: relative units become a
    /// multiplier on the parent.
    fn to_length(self) -> Length {
        match self {
            Size::Pt(v) => Length::Abs(v),
            Size::Px(v) => Length::Abs(v * 0.75),
            Size::Rel(m) => Length::Rel(m),
        }
    }

    /// The rich-text spelling of [`Self::to_length`]: `Rem` semantics
    /// for relative units, since the run's base size is the root text
    /// size.
    fn to_spec(self) -> LengthSpec {
        match self {
            Size::Pt(v) => LengthSpec::Pt(v),
            Size::Px(v) => LengthSpec::Pt(v * 0.75),
            Size::Rel(m) => LengthSpec::Rem(m),
        }
    }
}

/// A `line-height` as written: a unitless multiple, or a size.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LineHeight {
    Mult(f64),
    Size(Size),
}

impl LineHeight {
    /// For a [`TextElement`]: multiples and relative sizes are both
    /// multipliers on the resolved text size.
    fn to_length(self) -> Length {
        match self {
            LineHeight::Mult(m) => Length::Rel(m),
            LineHeight::Size(s) => s.to_length(),
        }
    }

    /// The rich-text spelling.
    fn to_spec(self) -> LineHeightSpec {
        match self {
            LineHeight::Mult(m) => LineHeightSpec::Mult(m),
            LineHeight::Size(Size::Rel(m)) => LineHeightSpec::Mult(m),
            LineHeight::Size(Size::Pt(v)) => LineHeightSpec::Pt(v),
            LineHeight::Size(Size::Px(v)) => LineHeightSpec::Pt(v * 0.75),
        }
    }
}

/// Fields shared by every typography options block.
#[derive(Debug, Clone, Default, PartialEq)]
struct TypeOptions {
    family: Option<String>,
    weight: Option<FontWeight>,
    style: Option<FontStyle>,
    size: Option<Size>,
    lineheight: Option<LineHeight>,
    color: Option<ColorValue>,
    background_color: Option<ColorValue>,
    /// `decoration: underline` on `link` — the one text-decoration
    /// field the format defines.
    underline: Option<bool>,
}

impl TypeOptions {
    /// The family / weight / style / size core as a rich-text delta.
    fn delta(&self) -> StyleDelta {
        StyleDelta {
            family: self.family.clone(),
            weight: self.weight.map(|w| w.0),
            italic: self.style.map(|s| matches!(s, FontStyle::Italic)),
            size: self.size.map(Size::to_spec),
            underline: self.underline,
            ..StyleDelta::default()
        }
    }
}

/// The parsed `typography` section: the options blocks that feed the
/// theme tree, plus the `fonts` source list (surfaced on
/// [`Brand::fonts`]; it doesn't bear on the theme itself).
#[derive(Debug, Clone, Default, PartialEq)]
struct TypographySection {
    fonts: Vec<BrandFont>,
    base: Option<TypeOptions>,
    headings: Option<TypeOptions>,
    monospace: Option<TypeOptions>,
    monospace_inline: Option<TypeOptions>,
    monospace_block: Option<TypeOptions>,
    link: Option<TypeOptions>,
}

fn parse_typography_section(value: &Value) -> Result<TypographySection, BrandError> {
    let map = value.as_mapping().ok_or(BrandError::Type {
        path: "typography".to_string(),
        expected: "a mapping",
    })?;
    let mut section = TypographySection::default();
    for (key, value) in map {
        let Some(key) = key.as_str() else { continue };
        if key == "fonts" {
            let seq = value.as_sequence().ok_or(BrandError::Type {
                path: "typography.fonts".to_string(),
                expected: "a list of font definitions",
            })?;
            for (i, entry) in seq.iter().enumerate() {
                section
                    .fonts
                    .push(parse_brand_font(entry, &format!("typography.fonts[{i}]"))?);
            }
            continue;
        }
        let slot = match key {
            "base" => &mut section.base,
            "headings" => &mut section.headings,
            "monospace" => &mut section.monospace,
            "monospace-inline" => &mut section.monospace_inline,
            "monospace-block" => &mut section.monospace_block,
            "link" => &mut section.link,
            _ => continue,
        };
        *slot = Some(parse_type_options(value, &format!("typography.{key}"))?);
    }
    Ok(section)
}

/// One `typography.fonts` entry. `weight` and `style` fill with the
/// format's defaults (`[400, 700]` / `[normal]`) when absent.
fn parse_brand_font(value: &Value, path: &str) -> Result<BrandFont, BrandError> {
    let map = value.as_mapping().ok_or(BrandError::Type {
        path: path.to_string(),
        expected: "a font definition mapping",
    })?;
    let family = map
        .get("family")
        .and_then(Value::as_str)
        .ok_or(BrandError::Type {
            path: format!("{path}.family"),
            expected: "a font-family string",
        })?
        .to_string();
    let source = match map.get("source").and_then(Value::as_str) {
        None => BrandFontSource::Unspecified,
        Some("google") => BrandFontSource::Google,
        Some("bunny") => BrandFontSource::Bunny,
        Some("file") => BrandFontSource::File,
        Some("system") => BrandFontSource::System,
        Some(_) => {
            return Err(BrandError::Type {
                path: format!("{path}.source"),
                expected: "`google`, `bunny`, `file` or `system`",
            })
        }
    };
    let weight = match map.get("weight") {
        None => vec![FontWeight::REGULAR, FontWeight::BOLD],
        Some(v) => parse_weight_list(v, &format!("{path}.weight"))?,
    };
    let style = match map.get("style") {
        None => vec![FontStyle::Normal],
        Some(v) => parse_style_list(v, &format!("{path}.style"))?,
    };
    let display = match map.get("display") {
        None => None,
        Some(v) => {
            let display = match v.as_str() {
                Some("auto") => FontDisplay::Auto,
                Some("block") => FontDisplay::Block,
                Some("swap") => FontDisplay::Swap,
                Some("fallback") => FontDisplay::Fallback,
                Some("optional") => FontDisplay::Optional,
                _ => {
                    return Err(BrandError::Type {
                        path: format!("{path}.display"),
                        expected: "`auto`, `block`, `swap`, `fallback` or `optional`",
                    })
                }
            };
            Some(display)
        }
    };
    let files = match map.get("files") {
        None => Vec::new(),
        Some(v) => {
            let seq = v.as_sequence().ok_or(BrandError::Type {
                path: format!("{path}.files"),
                expected: "a list of paths or file mappings",
            })?;
            seq.iter()
                .enumerate()
                .map(|(i, f)| parse_brand_font_file(f, &format!("{path}.files[{i}]")))
                .collect::<Result<_, _>>()?
        }
    };
    Ok(BrandFont {
        family,
        source,
        weight,
        style,
        display,
        files,
    })
}

/// One `files` entry of a `source: file` font: a bare path, or a
/// mapping with the cut the file provides.
fn parse_brand_font_file(value: &Value, path: &str) -> Result<BrandFontFile, BrandError> {
    if let Some(p) = value.as_str() {
        return Ok(BrandFontFile {
            path: p.to_string(),
            weight: None,
            style: None,
        });
    }
    let map = value.as_mapping().ok_or(BrandError::Type {
        path: path.to_string(),
        expected: "a path or a file mapping",
    })?;
    let p = map
        .get("path")
        .and_then(Value::as_str)
        .ok_or(BrandError::Type {
            path: format!("{path}.path"),
            expected: "a font-file path or URL",
        })?
        .to_string();
    let weight = map
        .get("weight")
        .map(|v| parse_weight(v, &format!("{path}.weight")))
        .transpose()?;
    let style = map
        .get("style")
        .map(|v| parse_style(v, &format!("{path}.style")))
        .transpose()?;
    Ok(BrandFontFile {
        path: p,
        weight,
        style,
    })
}

/// A fonts-list `weight`: one weight or a list of them.
fn parse_weight_list(value: &Value, path: &str) -> Result<Vec<FontWeight>, BrandError> {
    if let Some(seq) = value.as_sequence() {
        return seq
            .iter()
            .map(|v| parse_weight(v, path))
            .collect::<Result<_, _>>();
    }
    Ok(vec![parse_weight(value, path)?])
}

/// A fonts-list `style`: one style or a list of them. The schema's
/// `oblique` carries no angle; it reads at the CSS default slant of
/// 14°.
fn parse_style_list(value: &Value, path: &str) -> Result<Vec<FontStyle>, BrandError> {
    let one = |s: &str| -> Option<FontStyle> {
        match s.to_ascii_lowercase().as_str() {
            "normal" => Some(FontStyle::Normal),
            "italic" => Some(FontStyle::Italic),
            "oblique" => Some(FontStyle::Oblique(14.0)),
            _ => None,
        }
    };
    let mut styles = Vec::new();
    let values: Vec<&Value> = match value.as_sequence() {
        Some(seq) => seq.iter().collect(),
        None => vec![value],
    };
    for v in values {
        let Some(style) = v.as_str().and_then(one) else {
            return Err(BrandError::Type {
                path: path.to_string(),
                expected: "`normal`, `italic` or `oblique`",
            });
        };
        styles.push(style);
    }
    Ok(styles)
}

fn parse_type_options(value: &Value, path: &str) -> Result<TypeOptions, BrandError> {
    // A slot spelled as a bare string is the family shorthand the
    // format allows: `base: Nunito Sans` is `{family: Nunito Sans}`.
    if let Some(family) = value.as_str() {
        return Ok(TypeOptions {
            family: Some(family.to_string()),
            ..TypeOptions::default()
        });
    }
    let map = value.as_mapping().ok_or(BrandError::Type {
        path: path.to_string(),
        expected: "a font-family string or a mapping",
    })?;
    let mut out = TypeOptions::default();
    for (key, value) in map {
        let Some(key) = key.as_str() else { continue };
        let field_path = format!("{path}.{key}");
        match key {
            "family" => {
                out.family = Some(
                    value
                        .as_str()
                        .ok_or(BrandError::Type {
                            path: field_path,
                            expected: "a font-family string",
                        })?
                        .to_string(),
                );
            }
            "weight" => out.weight = Some(parse_weight(value, &field_path)?),
            "style" => out.style = Some(parse_style(value, &field_path)?),
            "size" => out.size = Some(parse_size(value, &field_path)?),
            "line-height" => out.lineheight = Some(parse_lineheight(value, &field_path)?),
            "color" => out.color = Some(parse_color_value(value, &field_path)?),
            "background-color" => {
                out.background_color = Some(parse_color_value(value, &field_path)?)
            }
            "decoration" => {
                out.underline = match value.as_str() {
                    Some("underline") => Some(true),
                    Some("none") => Some(false),
                    _ => {
                        return Err(BrandError::Type {
                            path: field_path,
                            expected: "`underline` or `none`",
                        })
                    }
                };
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Parse a CSS-style family list into a fallback chain: quoted or
/// bare names, with the CSS generic keywords mapping to
/// [`GenericFamilyKind`].
fn parse_family_chain(family: &str) -> Vec<FontFamilyEntry> {
    family
        .split(',')
        .map(|part| {
            let name = part.trim().trim_matches(|c| c == '"' || c == '\'').trim();
            match name.to_ascii_lowercase().as_str() {
                "serif" => FontFamilyEntry::Generic(GenericFamilyKind::Serif),
                "sans-serif" => FontFamilyEntry::Generic(GenericFamilyKind::SansSerif),
                "monospace" => FontFamilyEntry::Generic(GenericFamilyKind::Mono),
                "cursive" => FontFamilyEntry::Generic(GenericFamilyKind::Cursive),
                "fantasy" => FontFamilyEntry::Generic(GenericFamilyKind::Fantasy),
                "system-ui" => FontFamilyEntry::Generic(GenericFamilyKind::SystemUi),
                _ => FontFamilyEntry::Named(name.to_string()),
            }
        })
        .filter(|entry| !matches!(entry, FontFamilyEntry::Named(n) if n.is_empty()))
        .collect()
}

/// A weight is a number in `1..=1000` or a CSS weight name.
fn parse_weight(value: &Value, path: &str) -> Result<FontWeight, BrandError> {
    let invalid = || BrandError::InvalidWeight {
        path: path.to_string(),
        value: format!("{value:?}"),
    };
    if let Some(n) = value.as_f64() {
        if n.fract() == 0.0 && (1.0..=1000.0).contains(&n) {
            return Ok(FontWeight(n as u16));
        }
        return Err(invalid());
    }
    let Some(name) = value.as_str() else {
        return Err(invalid());
    };
    let weight = match name.to_ascii_lowercase().as_str() {
        "thin" | "hairline" => 100,
        "extra-light" | "ultra-light" => 200,
        "light" => 300,
        "normal" | "regular" => 400,
        "medium" => 500,
        "semi-bold" | "demi-bold" => 600,
        "bold" => 700,
        "extra-bold" | "ultra-bold" => 800,
        "black" | "heavy" => 900,
        _ => {
            // Numeric strings ("450") are accepted too.
            let n: u16 = name.trim().parse().map_err(|_| invalid())?;
            if !(1..=1000).contains(&n) {
                return Err(invalid());
            }
            n
        }
    };
    Ok(FontWeight(weight))
}

/// A style is `normal` or `italic`; a sequence of both reads as
/// italic, matching the schema's two-value allowance.
fn parse_style(value: &Value, path: &str) -> Result<FontStyle, BrandError> {
    let one = |s: &str| -> Option<FontStyle> {
        match s.to_ascii_lowercase().as_str() {
            "normal" => Some(FontStyle::Normal),
            "italic" => Some(FontStyle::Italic),
            _ => None,
        }
    };
    if let Some(s) = value.as_str() {
        return one(s).ok_or(BrandError::Type {
            path: path.to_string(),
            expected: "`normal` or `italic`",
        });
    }
    if let Some(seq) = value.as_sequence() {
        let mut style = FontStyle::Normal;
        for v in seq {
            let Some(s) = v.as_str().and_then(one) else {
                return Err(BrandError::Type {
                    path: path.to_string(),
                    expected: "`normal` or `italic`",
                });
            };
            if s == FontStyle::Italic {
                style = FontStyle::Italic;
            }
        }
        return Ok(style);
    }
    Err(BrandError::Type {
        path: path.to_string(),
        expected: "`normal` or `italic`",
    })
}

/// A size string: a number with a `pt` / `px` / `em` / `rem` / `%`
/// unit; a unitless number reads as points.
fn parse_size(value: &Value, path: &str) -> Result<Size, BrandError> {
    let invalid = || BrandError::InvalidSize {
        path: path.to_string(),
        value: format!("{value:?}"),
    };
    if let Some(n) = value.as_f64() {
        return Ok(Size::Pt(n));
    }
    let Some(s) = value.as_str() else {
        return Err(invalid());
    };
    parse_size_str(s.trim()).ok_or_else(invalid)
}

fn parse_size_str(s: &str) -> Option<Size> {
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'));
    let (num, unit) = match split {
        Some(i) => s.split_at(i),
        None => (s, ""),
    };
    let v: f64 = num.trim().parse().ok()?;
    match unit.trim().to_ascii_lowercase().as_str() {
        "" | "pt" => Some(Size::Pt(v)),
        "px" => Some(Size::Px(v)),
        "em" | "rem" => Some(Size::Rel(v)),
        "%" => Some(Size::Rel(v / 100.0)),
        _ => None,
    }
}

/// A `line-height`: a unitless number is a multiple of the font size;
/// anything else parses as a size.
fn parse_lineheight(value: &Value, path: &str) -> Result<LineHeight, BrandError> {
    let invalid = || BrandError::InvalidSize {
        path: path.to_string(),
        value: format!("{value:?}"),
    };
    if let Some(n) = value.as_f64() {
        return Ok(LineHeight::Mult(n));
    }
    let Some(s) = value.as_str() else {
        return Err(invalid());
    };
    let s = s.trim();
    if let Ok(n) = s.parse::<f64>() {
        return Ok(LineHeight::Mult(n));
    }
    parse_size_str(s).map(LineHeight::Size).ok_or_else(invalid)
}

// ─── Literal color parsing ──────────────────────────────────────────────────

/// Parse a literal color string: `#rgb` / `#rgba` / `#rrggbb` /
/// `#rrggbbaa`, `rgb(r, g, b)` / `rgba(r, g, b, a)`, or a CSS color
/// keyword. `transparent` parses as black at zero alpha.
fn parse_color(value: &str) -> Option<Color> {
    let s = value.trim();
    if let Some(hex) = s.strip_prefix('#') {
        return parse_hex(hex);
    }
    let lower = s.to_ascii_lowercase();
    if lower == "transparent" {
        return Some(Color::new([0.0, 0.0, 0.0, 0.0]));
    }
    if let Some(rgb) = css_color(&lower) {
        return Some(zygos::color::rgb8(rgb[0], rgb[1], rgb[2]));
    }
    let inner = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))?;
    let mut channels = [0.0f32; 4];
    channels[3] = 1.0;
    for (i, part) in inner.split(',').enumerate() {
        if i > 3 {
            return None;
        }
        let v: f32 = part.trim().parse().ok()?;
        channels[i] = if i == 3 { v } else { v / 255.0 };
    }
    Some(Color::new(channels))
}

fn parse_hex(hex: &str) -> Option<Color> {
    let nibble = |c: u8| -> Option<f32> {
        let v = (c as char).to_digit(16)?;
        Some(v as f32 / 15.0)
    };
    let byte = |pair: &[u8]| -> Option<f32> {
        let v = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        Some(v as f32 / 255.0)
    };
    let b = hex.as_bytes();
    let channels = match b.len() {
        3 | 4 => {
            let mut c = [nibble(b[0])?, nibble(b[1])?, nibble(b[2])?, 1.0];
            if b.len() == 4 {
                c[3] = nibble(b[3])?;
            }
            c
        }
        6 | 8 => {
            let mut c = [byte(&b[0..2])?, byte(&b[2..4])?, byte(&b[4..6])?, 1.0];
            if b.len() == 8 {
                c[3] = byte(&b[6..8])?;
            }
            c
        }
        _ => return None,
    };
    Some(Color::new(channels))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::DEFAULT_TEXT_SIZE_PT;
    use crate::palette::Palette;

    const POSIT: &str = "
meta:
  name: brand.yml
color:
  palette:
    orange: \"#FF6F20\"
    pink: \"#FF3D7F\"
    green: \"#28A745\"
  primary: orange
  success: green
  danger: pink
typography:
  base:
    family: Open Sans, sans-serif
    line-height: 1.6
  headings:
    family: Rubik
    weight: normal
  monospace:
    family: IBM Plex Mono
    size: 0.9em
";

    #[test]
    fn brand_colors_become_anchors_and_named_colors() {
        let brand = Brand::from_yaml_str(POSIT).unwrap();
        let theme = brand.theme();
        assert_eq!(theme.palette.named["primary"], ThemeColor::named("orange"));
        let orange = ThemeColor::named("orange").resolve(&theme.palette);
        let primary = ThemeColor::named("primary").resolve(&theme.palette);
        assert_eq!(orange, primary);
        assert_eq!(theme.palette.accent, orange);
        // Unset anchors keep the base theme's values.
        assert_eq!(theme.palette.paper, Palette::default().paper);
    }

    #[test]
    fn foreground_background_anchor_the_palette() {
        let brand = Brand::from_yaml_str(
            "
color:
  background: \"#1A1A1A\"
  foreground: white
  primary: \"#FF6F20\"
",
        )
        .unwrap();
        let theme = brand.theme();
        let ink = theme.palette.ink;
        assert!((ink.components[0] - 1.0).abs() < 1e-6);
        assert!((theme.palette.paper.components[0] - 0x1A as f32 / 255.0).abs() < 1e-6);
        // The named ramp re-resolves against the new anchors: the
        // default grid (paper) is now the brand background.
        assert_eq!(
            ThemeColor::named("grid").resolve(&theme.palette),
            theme.palette.paper
        );
    }

    #[test]
    fn light_dark_branches_follow_the_mode() {
        let brand = Brand::from_yaml_str(
            "
color:
  background:
    light: white
    dark: black
  foreground:
    light: black
",
        )
        .unwrap();
        let light = brand.theme();
        assert!((light.palette.paper.components[0] - 1.0).abs() < 1e-6);
        let dark = brand.theme_dark();
        assert!(dark.palette.paper.components[0].abs() < 1e-6);
        // A missing branch falls back to the other.
        assert!((dark.palette.ink.components[0] - 0.0).abs() < 1e-6);
        assert!((light.palette.ink.components[0] - 0.0).abs() < 1e-6);
    }

    #[test]
    fn base_typography_lands_on_root_text() {
        let brand = Brand::from_yaml_str(POSIT).unwrap();
        let theme = brand.theme();
        assert_eq!(
            theme.text.font.family,
            Some(vec![
                FontFamilyEntry::Named("Open Sans".to_string()),
                FontFamilyEntry::Generic(GenericFamilyKind::SansSerif),
            ])
        );
        assert_eq!(theme.text.lineheight, Some(Length::Rel(1.6)));
    }

    #[test]
    fn base_size_resolves_relative_units_against_the_default_text_size() {
        let brand = Brand::from_yaml_str(
            "
typography:
  base:
    size: 1.5em
  monospace:
    size: 12pt
",
        )
        .unwrap();
        let theme = brand.theme();
        assert_eq!(
            theme.text.size_pt,
            Some(Length::Abs(DEFAULT_TEXT_SIZE_PT * 1.5))
        );
    }

    #[test]
    fn headings_land_on_title_and_subtitle() {
        let brand = Brand::from_yaml_str(POSIT).unwrap();
        let theme = brand.theme();
        for slot in [&theme.title, &theme.subtitle] {
            let Element::Set(text) = slot else {
                panic!("headings should set the slot");
            };
            assert_eq!(
                text.font.family,
                Some(vec![FontFamilyEntry::Named("Rubik".to_string())])
            );
            assert_eq!(text.font.weight, Some(FontWeight::REGULAR));
        }
    }

    #[test]
    fn monospace_lands_on_the_rich_text_code_selectors() {
        let brand = Brand::from_yaml_str(POSIT).unwrap();
        let theme = brand.theme();
        let code = theme.rich_text.get("code").unwrap();
        assert_eq!(code.family, Some("IBM Plex Mono".to_string()));
        assert_eq!(code.size, Some(LengthSpec::Rem(0.9)));
        let block = theme.rich_text.get("code_block").unwrap();
        assert_eq!(block.family, Some("IBM Plex Mono".to_string()));
    }

    #[test]
    fn reference_cycles_error_instead_of_looping() {
        let err = Brand::from_yaml_str(
            "
color:
  background:
    light: foreground
  foreground: background
",
        )
        .unwrap()
        .color
        .resolve("background", BrandMode::Light)
        .unwrap_err();
        assert!(matches!(err, BrandError::CyclicColor { .. }));
    }

    #[test]
    fn invalid_color_reports_the_path() {
        let brand = Brand::from_yaml_str(
            "
color:
  background: not-a-color
",
        )
        .unwrap();
        let err = brand
            .color
            .resolve("background", BrandMode::Light)
            .unwrap_err();
        assert!(matches!(err, BrandError::InvalidColor { .. }));
    }

    #[test]
    fn weights_accept_names_and_numbers() {
        assert_eq!(
            parse_weight(&Value::from("bold"), "w").unwrap(),
            FontWeight::BOLD
        );
        assert_eq!(
            parse_weight(&Value::from(450), "w").unwrap(),
            FontWeight(450)
        );
        assert_eq!(
            parse_weight(&Value::from("semi-bold"), "w").unwrap(),
            FontWeight::SEMIBOLD
        );
        assert!(parse_weight(&Value::from(1200), "w").is_err());
    }

    #[test]
    fn font_sources_parse_with_schema_defaults() {
        let brand = Brand::from_yaml_str(
            "
typography:
  fonts:
    - family: Open Sans
      source: google
      weight: [normal, bold]
    - family: IBM Plex Mono
      source: google
    - family: Local Sans
    - family: Brand Serif
      source: file
      files:
        - fonts/brand-serif-regular.otf
        - path: fonts/brand-serif-bold.otf
          weight: 700
          style: normal
",
        )
        .unwrap();
        assert_eq!(brand.fonts.len(), 4);

        let open_sans = &brand.fonts[0];
        assert_eq!(open_sans.family, "Open Sans");
        assert_eq!(open_sans.source, BrandFontSource::Google);
        assert_eq!(
            open_sans.weight,
            vec![FontWeight::REGULAR, FontWeight::BOLD]
        );
        assert_eq!(open_sans.style, vec![FontStyle::Normal]);
        assert_eq!(open_sans.display, None);
        assert!(open_sans.files.is_empty());

        // Absent weight / style fill with the format's defaults.
        let plex = &brand.fonts[1];
        assert_eq!(plex.weight, vec![FontWeight::REGULAR, FontWeight::BOLD]);

        // No source reads as Unspecified.
        assert_eq!(brand.fonts[2].source, BrandFontSource::Unspecified);

        // File entries accept bare paths and cut mappings.
        let serif = &brand.fonts[3];
        assert_eq!(serif.source, BrandFontSource::File);
        assert_eq!(serif.files.len(), 2);
        assert_eq!(serif.files[0].path, "fonts/brand-serif-regular.otf");
        assert_eq!(serif.files[0].weight, None);
        assert_eq!(serif.files[1].path, "fonts/brand-serif-bold.otf");
        assert_eq!(serif.files[1].weight, Some(FontWeight::BOLD));
        assert_eq!(serif.files[1].style, Some(FontStyle::Normal));
    }

    #[test]
    fn literal_colors_parse() {
        let c = parse_color("#FF6F20").unwrap();
        assert!((c.components[0] - 1.0).abs() < 1e-6);
        assert!((c.components[1] - 0x6F as f32 / 255.0).abs() < 1e-6);
        let c = parse_color("rgb(255, 111, 32)").unwrap();
        assert!((c.components[2] - 32.0 / 255.0).abs() < 1e-6);
        assert!(parse_color("rebeccapurple").is_some());
        assert!(parse_color("#abc").is_some());
        assert!(parse_color("not a color").is_none());
    }
}
