//! JSON round-tripping of the theme tree through the `serde` derives.
#![cfg(feature = "serde")]

use agalma::theme::{Theme, ThemePart};

/// Serialize, read back, and serialize again: both JSON trees must match.
fn assert_round_trips(theme: &Theme) {
    let before = serde_json::to_value(theme).expect("theme serializes");
    let back: Theme = serde_json::from_value(before.clone()).expect("theme deserializes");
    let after = serde_json::to_value(&back).expect("theme re-serializes");
    assert_eq!(before, after);
}

#[test]
fn default_theme_round_trips() {
    assert_round_trips(&Theme::default());
}

#[test]
fn dark_theme_round_trips() {
    assert_round_trips(&Theme::dark());
}

#[test]
fn theme_without_rich_text_reads_with_the_default_sheet() {
    let mut json = serde_json::to_value(Theme::default()).expect("theme serializes");
    json.as_object_mut()
        .expect("theme is a JSON object")
        .remove("rich_text");
    let theme: Theme = serde_json::from_value(json).expect("theme deserializes");
    assert_eq!(theme.rich_text, Theme::default().rich_text);
}

#[test]
fn empty_theme_part_deserializes() {
    let part: ThemePart = serde_json::from_str("{}").expect("empty part deserializes");
    assert_eq!(part, ThemePart::default());
}
