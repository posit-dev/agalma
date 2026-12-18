//! Real-world `_brand.yml` documents loading into themes end to end.
#![cfg(feature = "brand")]

use agalma::brand::Brand;
use agalma::font::FontWeight;
use agalma::palette::ThemeColor;
use agalma::rich::length::{LengthSpec, LineHeightSpec};
use agalma::theme::element::Element;
use agalma::Length;

/// Posit Software's own `_brand.yml` (from the brand-yml
/// documentation site). Exercises the whole mapping: palette
/// references in the semantic slots, every semantic slot set, and
/// all of the typography blocks including `monospace-inline` /
/// `monospace-block` and `link.decoration`.
const POSIT_BRAND: &str = include_str!("fixtures/brand_posit.yml");

fn hex(r: u8, g: u8, b: u8) -> zygos::color::Color {
    zygos::color::rgb8(r, g, b)
}

#[test]
fn posit_brand_anchors_the_palette() {
    let theme = Brand::from_yaml_str(POSIT_BRAND).unwrap().theme();

    assert_eq!(theme.palette.paper, hex(0xF9, 0xF9, 0xF9));
    assert_eq!(theme.palette.ink, hex(0x1A, 0x1A, 0x1A));
    assert_eq!(theme.palette.accent, hex(0xFF, 0x6F, 0x20));

    // Semantic slots referencing palette entries stay live named
    // references and resolve through the merged map.
    assert_eq!(
        theme.palette.named["secondary"],
        ThemeColor::named("gray-dark")
    );
    assert_eq!(
        ThemeColor::named("secondary").resolve(&theme.palette),
        hex(0x34, 0x3A, 0x40)
    );
    assert_eq!(
        ThemeColor::named("danger").resolve(&theme.palette),
        hex(0xFF, 0x3D, 0x7F)
    );
    // The default ramp re-resolves against the brand anchors: the
    // grid (paper) is Posit's off-white, and the panel grey is a
    // blend toward Posit's near-black ink.
    assert_eq!(
        ThemeColor::named("grid").resolve(&theme.palette),
        theme.palette.paper
    );
}

#[test]
fn posit_brand_typography_lands_on_the_theme() {
    let theme = Brand::from_yaml_str(POSIT_BRAND).unwrap().theme();

    // base → root text. `meta.name` is a mapping here, not a string,
    // so the brand carries no name.
    let family = theme.text.font.family.as_ref().unwrap();
    assert!(matches!(&family[0], agalma::font::FontFamilyEntry::Named(n) if n == "Open Sans"));
    assert_eq!(theme.text.lineheight, Some(Length::Rel(1.6)));

    // headings → title and subtitle.
    let Element::Set(title) = &theme.title else {
        panic!("headings should set the title slot");
    };
    assert_eq!(title.font.weight, Some(FontWeight(400)));

    // monospace + monospace-inline → the rich-text `code` selector.
    let code = theme.rich_text.get("code").unwrap();
    assert_eq!(code.family.as_deref(), Some("IBM Plex Mono"));
    assert_eq!(code.size, Some(LengthSpec::Rem(1.0)));
    assert_eq!(
        code.color.as_ref().map(|c| c.resolve(&theme.palette)),
        Some(hex(0xA5, 0x00, 0xB5))
    );
    assert_eq!(
        code.background.as_ref().map(|c| c.resolve(&theme.palette)),
        Some(hex(0xF0, 0xF0, 0xF0))
    );

    // monospace-block → `code_block`, with its line-height.
    let block = theme.rich_text.get("code_block").unwrap();
    assert_eq!(block.family.as_deref(), Some("IBM Plex Mono"));
    assert_eq!(block.lineheight, Some(LineHeightSpec::Mult(1.2)));
    assert_eq!(
        block.background.as_ref().map(|c| c.resolve(&theme.palette)),
        Some(hex(0xF0, 0xF0, 0xF0))
    );

    // link → `link`, color referencing the palette's red, with the
    // underline decoration.
    let link = theme.rich_text.get("link").unwrap();
    assert_eq!(link.underline, Some(true));
    assert_eq!(
        link.color.as_ref().map(|c| c.resolve(&theme.palette)),
        Some(hex(0xDC, 0x35, 0x45))
    );
}

#[test]
fn posit_brand_font_sources_are_exposed() {
    use agalma::brand::BrandFontSource;
    let brand = Brand::from_yaml_str(POSIT_BRAND).unwrap();
    assert_eq!(brand.fonts.len(), 3);
    assert!(brand
        .fonts
        .iter()
        .all(|f| f.source == BrandFontSource::Google));
    let open_sans = &brand.fonts[0];
    assert_eq!(open_sans.family, "Open Sans");
    assert_eq!(
        open_sans.weight,
        vec![FontWeight::REGULAR, FontWeight::BOLD]
    );
    let rubik = &brand.fonts[2];
    assert_eq!(
        rubik.weight,
        vec![
            FontWeight(400),
            FontWeight(600),
            FontWeight(700),
            FontWeight(900),
        ]
    );
}

#[test]
fn posit_brand_theme_part_merges_over_any_base() {
    let brand = Brand::from_yaml_str(POSIT_BRAND).unwrap();
    let theme = agalma::theme::Theme::dark().merge(&brand.theme_part(Default::default()));
    // The part is base-agnostic: anchors come from the brand, the
    // rest of the dark theme's chrome is untouched.
    assert_eq!(theme.palette.paper, hex(0xF9, 0xF9, 0xF9));
    assert_eq!(theme.palette.accent, hex(0xFF, 0x6F, 0x20));
}

/// Typography slots spelled as bare family strings — the shorthand
/// the format allows (`base: Nunito Sans`) — parse as the family and
/// nothing else, and the theme carries the family.
#[test]
fn typography_slots_take_a_family_string() {
    let brand = Brand::from_yaml_str(
        "color:\n  palette:\n    ink: '#1A1A1A'\ntypography:\n  base: Nunito Sans\n  monospace: Fira Code\n",
    )
    .unwrap();
    let theme = brand.theme();
    let families = theme
        .text
        .font
        .family
        .as_ref()
        .expect("base: <family> lands on the root text element");
    assert!(matches!(&families[0], agalma::font::FontFamilyEntry::Named(n) if n == "Nunito Sans"));
    let code = theme.rich_text.get("code").unwrap();
    assert_eq!(code.family.as_deref(), Some("Fira Code"));
}
