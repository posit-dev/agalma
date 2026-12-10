//! The `palette` section — the concrete anchors and the named-color
//! map — and the named-reference validation a theme-producing load
//! runs over the merged palette: unknown names and reference cycles.

use std::collections::BTreeMap;

use serde_yaml::Value;

use super::error::{Result, ThemeYamlError};
use super::scalar;
use super::value::Map;
use crate::theme::{Palette, PalettePart, Theme, ThemeColor, ThemePart};

/// Parse the `palette` block into a [`PalettePart`]: anchors
/// individually, `named` per entry (`none` removes one where the part
/// lands). A definition naming the entry it replaces is a deferred
/// self-reference — resolved against the palette in place when the
/// part is applied. Registers the file's own named entries in
/// `parse_palette`, the palette subsequent sections parse colors
/// against, so a name the file defines takes precedence over a CSS
/// keyword.
pub(crate) fn apply_palette(
    part: &mut ThemePart,
    map: &mut Map,
    parse_palette: &mut Palette,
) -> Result<()> {
    let Some(v) = map.take("palette")? else {
        return Ok(());
    };
    let mut pmap = Map::track("palette", v)?;
    let mut palette_part = PalettePart::default();
    if let Some(c) = pmap.take("paper")? {
        palette_part.paper = Some(scalar::parse_concrete_color(c, "palette.paper")?);
    }
    if let Some(c) = pmap.take("ink")? {
        palette_part.ink = Some(scalar::parse_concrete_color(c, "palette.ink")?);
    }
    if let Some(c) = pmap.take("accent")? {
        palette_part.accent = Some(scalar::parse_concrete_color(c, "palette.accent")?);
    }
    if let Some(named) = pmap.take("named")? {
        let Value::Mapping(entries) = named else {
            return Err(ThemeYamlError::at("palette.named", "expected a map"));
        };
        // Register the names up front, so a definition may reference
        // a sibling defined later in the same map (and outrank a CSS
        // keyword). Definitions themselves still parse symbolically.
        for k in entries.keys() {
            let name = k
                .as_str()
                .ok_or_else(|| ThemeYamlError::at("palette.named", "non-string color name"))?;
            // The color grammar tokenizes names as `[A-Za-z0-9_]+`;
            // anything else could be defined but never referenced.
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(ThemeYamlError::at(
                    format!("palette.named.{name}"),
                    "color names may only contain letters, digits and `_`",
                ));
            }
            // Structural keywords may not be defined as color names —
            // a definition could never be referenced, since the grammar
            // reads the word structurally everywhere.
            if matches!(name, "blank" | "inherit" | "none" | "null") {
                return Err(ThemeYamlError::at(
                    format!("palette.named.{name}"),
                    format!("`{name}` is a structural keyword, not a color name"),
                ));
            }
            parse_palette
                .named
                .insert(name.to_string(), ThemeColor::Ink);
        }
        for (k, def) in entries {
            let name = k
                .as_str()
                .ok_or_else(|| ThemeYamlError::at("palette.named", "non-string color name"))?;
            let path = format!("palette.named.{name}");
            if matches!(def, Value::Null) {
                return Err(ThemeYamlError::at(
                    path,
                    "null is not meaningful here — use `none` to remove an entry where \
                     the part lands",
                ));
            }
            if matches!(def, Value::String(s) if s == "none") {
                palette_part.named.insert(name.to_string(), None);
                continue;
            }
            let color = scalar::parse_color(def, parse_palette, &path)?;
            palette_part.named.insert(name.to_string(), Some(color));
        }
    }
    // `named`'s own keys are color names — open-ended — but the
    // palette map itself is closed.
    pmap.finish()?;
    // A reference cycle *within the file* is a load error regardless
    // of where the part lands. Self-edges are exempt: a self-reference
    // reads the definition in place where the part is applied.
    let local: BTreeMap<String, ThemeColor> = palette_part
        .named
        .iter()
        .filter_map(|(k, v)| v.clone().map(|c| (k.clone(), c)))
        .collect();
    check_reference_cycles(&local, true)?;
    part.palette = Some(palette_part);
    Ok(())
}

/// Error on a reference cycle through a named map. `allow_self`
/// exempts direct self-edges (a deferred self-reference, resolved at
/// application time); the post-merge check of a produced theme passes
/// `false`, since a self-loop there means the reference had no
/// inherited definition to read.
fn check_reference_cycles(named: &BTreeMap<String, ThemeColor>, allow_self: bool) -> Result<()> {
    fn visit(
        name: &str,
        named: &BTreeMap<String, ThemeColor>,
        allow_self: bool,
        stack: &mut Vec<String>,
    ) -> Result<()> {
        if let Some(pos) = stack.iter().position(|n| n == name) {
            let mut cycle: Vec<String> = stack[pos..].to_vec();
            cycle.push(name.to_string());
            return Err(ThemeYamlError::at(
                "palette.named",
                format!("reference cycle: {}", cycle.join(" → ")),
            ));
        }
        let Some(def) = named.get(name) else {
            return Ok(());
        };
        stack.push(name.to_string());
        let mut referenced = Vec::new();
        named_refs(def, &mut referenced);
        for r in referenced {
            if allow_self && r == name {
                continue;
            }
            visit(&r, named, allow_self, stack)?;
        }
        stack.pop();
        Ok(())
    }
    for name in named.keys() {
        visit(name, named, allow_self, &mut Vec::new())?;
    }
    Ok(())
}

/// The palette names `color` references, in expression order.
fn named_refs(color: &ThemeColor, out: &mut Vec<String>) {
    match color {
        ThemeColor::Named(n) => out.push(n.clone()),
        ThemeColor::Mix(a, b, _, _) => {
            named_refs(a, out);
            named_refs(b, out);
        }
        ThemeColor::Alpha(inner, _) => named_refs(inner, out),
        _ => {}
    }
}

/// Validate a theme-producing load whole: every named color reference
/// resolves against the merged palette, and the palette holds no
/// reference cycle. A part load skips this — names it doesn't define
/// resolve where it lands.
pub(crate) fn validate_theme(theme: &Theme) -> Result<()> {
    validate_theme_colors(theme)?;
    // A direct self-loop means a self-reference found no inherited
    // definition to read — name it before the generic cycle check.
    for (name, def) in &theme.palette.named {
        let mut refs = Vec::new();
        named_refs(def, &mut refs);
        if refs.iter().any(|r| r == name) {
            return Err(ThemeYamlError::at(
                format!("palette.named.{name}"),
                format!("`{name}` references itself but has no inherited definition"),
            ));
        }
    }
    check_reference_cycles(&theme.palette.named, false)
}

/// Every `Named` reference a produced theme makes must name an entry
/// its palette holds — the post-merge counterpart of parse-time
/// validation, since parsing is base-less.
fn validate_theme_colors(theme: &Theme) -> Result<()> {
    let mut missing: Vec<String> = Vec::new();
    crate::theme::walk::for_each_theme_color(theme, &mut |color| {
        let mut stack = vec![color];
        while let Some(c) = stack.pop() {
            match c {
                ThemeColor::Named(n) => {
                    if !theme.palette.named.contains_key(n) {
                        missing.push(n.clone());
                    }
                }
                ThemeColor::Mix(a, b, _, _) => {
                    stack.push(a);
                    stack.push(b);
                }
                ThemeColor::Alpha(inner, _) => stack.push(inner),
                _ => {}
            }
        }
    });
    missing.sort();
    missing.dedup();
    if let Some(first) = missing.first() {
        return Err(ThemeYamlError::at(
            "palette.named",
            format!("unknown palette color `{first}` — not defined by the theme's palette"),
        ));
    }
    Ok(())
}
