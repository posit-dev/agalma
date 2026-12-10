//! The `scales` map: default value sequences for the color, shape,
//! linetype, alpha, size and linewidth scales, each split by scale
//! type (`discrete` / `continuous`). Every sequence is a tri-state:
//! absent leaves the base, `null` clears it back to no-opinion, a
//! list replaces it wholesale.

use std::sync::Arc;

use serde_yaml::Value;

use super::error::{Result, ThemeYamlError};
use super::scalar;
use super::value::{self, Map};
use crate::theme::{
    ColorScaleDefaultsPart, LinetypeScaleDefaultsPart, Palette, ScaleDefaultsPart,
    ShapeScaleDefaultsPart, ThemeColor, ThemePart,
};

/// A list of colors (the discrete / continuous color sequences).
fn parse_color_seq(value: &Value, palette: &Palette, path: &str) -> Result<Vec<ThemeColor>> {
    let Value::Sequence(seq) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of colors"));
    };
    seq.iter()
        .enumerate()
        .map(|(i, v)| scalar::parse_color(v, palette, &format!("{path}[{i}]")))
        .collect()
}

/// A list of shape-registry names.
fn parse_shape_seq(value: &Value, path: &str) -> Result<Vec<Arc<str>>> {
    let Value::Sequence(seq) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of shape names"));
    };
    seq.iter()
        .enumerate()
        .map(|(i, v)| value::as_str(v, &format!("{path}[{i}]")).map(Arc::from))
        .collect()
}

/// A list of linetypes (each a named pattern or a step list).
fn parse_linetype_seq(value: &Value, path: &str) -> Result<Vec<Arc<[crate::style::LinetypeStep]>>> {
    let Value::Sequence(seq) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of linetypes"));
    };
    seq.iter()
        .enumerate()
        .map(|(i, v)| scalar::parse_linetype(v, &format!("{path}[{i}]")))
        .collect()
}

/// A list of alpha values, each in `0.0..=1.0`.
fn parse_alpha_seq(value: &Value, path: &str) -> Result<Vec<f32>> {
    let Value::Sequence(seq) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of alpha values"));
    };
    seq.iter()
        .enumerate()
        .map(|(i, v)| {
            let p = format!("{path}[{i}]");
            let a = value::as_f64(v, &p)? as f32;
            if !(0.0..=1.0).contains(&a) {
                return Err(ThemeYamlError::at(&p, "alpha must be in 0..=1"));
            }
            Ok(a)
        })
        .collect()
}

/// A list of lengths (the size / linewidth sequences; anchored
/// spellings like `0.8 * text.size` stay symbolic).
fn parse_length_seq(value: &Value, path: &str) -> Result<Vec<crate::length::Length>> {
    let Value::Sequence(seq) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of lengths"));
    };
    seq.iter()
        .enumerate()
        .map(|(i, v)| scalar::parse_length(v, &format!("{path}[{i}]")))
        .collect()
}

/// One scale kind's map: the `discrete` / `continuous` sequences,
/// parsed per kind with `parse_color` / `parse_shape` /
/// `parse_linetype`.
macro_rules! parse_kind {
    ($part:ident, $map:ident, $path:expr, {
        discrete: $discrete:expr, continuous: $continuous:expr $(,)?
    }) => {{
        let mut map = Map::track($path, $map)?;
        if let Some(v) = map.take_opt("discrete", $discrete)? {
            $part.discrete = Some(v);
        }
        if let Some(v) = map.take_opt("continuous", $continuous)? {
            $part.continuous = Some(v);
        }
        map.finish()?;
    }};
}

/// Parse the `scales` section onto `part`.
pub(crate) fn parse_scales(part: &mut ThemePart, value: &Value, palette: &Palette) -> Result<()> {
    let mut map = Map::track("scales", value)?;
    let mut scales = ScaleDefaultsPart::default();
    if let Some(v) = map.take("color")? {
        let mut color = ColorScaleDefaultsPart::default();
        parse_kind!(color, v, "scales.color", {
            discrete: |v, p| parse_color_seq(v, palette, p),
            continuous: |v, p| parse_color_seq(v, palette, p),
        });
        scales.color = Some(color);
    }
    if let Some(v) = map.take("shape")? {
        let mut shape = ShapeScaleDefaultsPart::default();
        parse_kind!(shape, v, "scales.shape", {
            discrete: parse_shape_seq,
            continuous: parse_shape_seq,
        });
        scales.shape = Some(shape);
    }
    if let Some(v) = map.take("linetype")? {
        let mut linetype = LinetypeScaleDefaultsPart::default();
        parse_kind!(linetype, v, "scales.linetype", {
            discrete: parse_linetype_seq,
            continuous: parse_linetype_seq,
        });
        scales.linetype = Some(linetype);
    }
    if let Some(v) = map.take("alpha")? {
        let mut alpha = crate::theme::AlphaScaleDefaultsPart::default();
        parse_kind!(alpha, v, "scales.alpha", {
            discrete: parse_alpha_seq,
            continuous: parse_alpha_seq,
        });
        scales.alpha = Some(alpha);
    }
    if let Some(v) = map.take("size")? {
        let mut size = crate::theme::SizeScaleDefaultsPart::default();
        parse_kind!(size, v, "scales.size", {
            discrete: parse_length_seq,
            continuous: parse_length_seq,
        });
        scales.size = Some(size);
    }
    if let Some(v) = map.take("linewidth")? {
        let mut linewidth = crate::theme::LinewidthScaleDefaultsPart::default();
        parse_kind!(linewidth, v, "scales.linewidth", {
            discrete: parse_length_seq,
            continuous: parse_length_seq,
        });
        scales.linewidth = Some(linewidth);
    }
    map.finish()?;
    part.scales = Some(scales);
    Ok(())
}
