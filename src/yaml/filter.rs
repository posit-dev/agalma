//! The `filter` grammar: how a [`Filter`] is spelled in a theme file.
//!
//! Three forms, mirroring the format's other micro-grammars:
//!
//! - **Call form** (a scalar): `blur(4pt)`, `shadow(6pt, 10pt, 8pt, ink)`,
//!   and the CSS color functions — `brightness(1.2)`, `grayscale(0.8)`, …
//! - **Named-key form** (a one-key mapping): `blur: 4pt`, or a structured
//!   primitive — `drop-shadow: {dx: 6pt, dy: 10pt, std_dev: 8pt, color: ink}`.
//! - **Graph form** (a sequence): each item is a named-key node plus
//!   optional `in:` (what the node reads) and `as:` (the name later nodes
//!   reference). The last node is the output; a graph whose output is a
//!   named node spells as `{nodes: [...], out: name}`.
//!
//! The forward-compat `unknown:` key carries a primitive this build does
//! not know as `{tag: N, payload: [bytes]}`, round-tripped untouched.

use serde_yaml::Value;

use super::error::{Result, ThemeYamlError};
use super::value::{self, Map};
use super::{scalar, words};
use crate::filter::*;
use crate::length::Length;
use crate::palette::Palette;

/// Parse a `filter:` value.
pub(crate) fn parse_filter(value: &Value, palette: &Palette, path: &str) -> Result<Filter> {
    match value {
        Value::String(s) => parse_call(s, palette, path),
        Value::Mapping(_) => {
            let mut map = Map::track(path, value)?;
            // The `nodes:` spelling carries a graph whose output is a
            // named node; a bare sequence spells the chain shape.
            if let Some(v) = map.take("nodes")? {
                let nodes_path = map.at("nodes");
                let Value::Sequence(items) = v else {
                    return Err(ThemeYamlError::at(&nodes_path, "expected a list of nodes"));
                };
                let nodes = parse_graph_nodes(items, palette, &nodes_path)?;
                let output = map.take_str("out")?.map(str::to_string);
                map.finish()?;
                return Ok(Filter::Graph(FilterGraph { nodes, output }));
            }
            let node = parse_named_primitive(&mut map, palette)?;
            map.finish()?;
            Ok(Filter::Single(node))
        }
        Value::Sequence(items) => Ok(Filter::Graph(FilterGraph {
            nodes: parse_graph_nodes(items, palette, path)?,
            output: None,
        })),
        _ => Err(ThemeYamlError::at(
            path,
            "expected a filter call, a named primitive, or a list of filter nodes",
        )),
    }
}

/// A graph's node list, in application order.
fn parse_graph_nodes(items: &[Value], palette: &Palette, path: &str) -> Result<Vec<FilterNode>> {
    let mut nodes = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let node_path = format!("{path}[{i}]");
        nodes.push(parse_node(item, palette, &node_path)?);
    }
    if nodes.is_empty() {
        return Err(ThemeYamlError::at(
            path,
            "a filter graph needs at least one node",
        ));
    }
    Ok(nodes)
}

/// One graph node: a named primitive plus optional `in` / `as` wiring.
fn parse_node(value: &Value, palette: &Palette, path: &str) -> Result<FilterNode> {
    let mut map = Map::track(path, value)?;
    let primitive = parse_named_primitive(&mut map, palette)?;
    let input = match map.take("in")? {
        Some(v) => parse_input(v, &map.at("in"))?,
        None => FilterInput::Previous,
    };
    let name = map.take_str("as")?.map(str::to_string);
    map.finish()?;
    Ok(FilterNode {
        primitive,
        input,
        name,
    })
}

/// The one key of a named-key mapping names the primitive; its value
/// carries the parameters. Dispatch tries each known key in turn.
fn parse_named_primitive(map: &mut Map<'_>, palette: &Palette) -> Result<FilterPrimitive> {
    for key in FILTER_KEYS {
        if let Some(v) = map.take(key)? {
            return parse_primitive(key, v, palette, &map.at(key));
        }
    }
    Err(ThemeYamlError::at(
        map.at("?"),
        format!("expected one of {}", FILTER_KEYS.join(", ")),
    ))
}

/// Every key `parse_named_primitive` dispatches on.
const FILTER_KEYS: &[&str] = &[
    "blur",
    "shadow",
    "drop-shadow",
    "drop-shadow-only",
    "glow",
    "inner-glow",
    "offset",
    "flood",
    "color-matrix",
    "component-transfer",
    "convolve-matrix",
    "morphology",
    "turbulence",
    "displacement-map",
    "tile",
    "image",
    "blend",
    "composite",
    "diffuse-lighting",
    "specular-lighting",
    "brightness",
    "contrast",
    "grayscale",
    "hue-rotate",
    "invert",
    "opacity",
    "saturate",
    "sepia",
    "unknown",
];

/// Parse the parameter value of the primitive named `key`.
fn parse_primitive(
    key: &str,
    value: &Value,
    palette: &Palette,
    path: &str,
) -> Result<FilterPrimitive> {
    match key {
        "blur" => Ok(FilterPrimitive::GaussianBlur {
            std_dev: scalar::parse_length(value, path)?,
        }),
        "shadow" | "drop-shadow" => parse_shadow(value, palette, path),
        "drop-shadow-only" => {
            let FilterPrimitive::DropShadow {
                dx,
                dy,
                std_dev,
                color,
            } = parse_shadow(value, palette, path)?
            else {
                unreachable!("parse_shadow builds only DropShadow")
            };
            Ok(FilterPrimitive::DropShadowOnly {
                dx,
                dy,
                std_dev,
                color,
            })
        }
        "glow" => {
            let mut map = Map::track(path, value)?;
            let std_dev = take_length(&mut map, "std_dev")?
                .ok_or_else(|| ThemeYamlError::at(map.at("std_dev"), "glow needs std_dev"))?;
            let color = match map.take("color")? {
                Some(v) => scalar::parse_color(v, palette, &map.at("color"))?,
                None => crate::palette::ThemeColor::Ink,
            };
            map.finish()?;
            Ok(FilterPrimitive::DropShadowOnly {
                dx: Length::Abs(0.0),
                dy: Length::Abs(0.0),
                std_dev,
                color,
            })
        }
        "offset" => {
            let mut map = Map::track(path, value)?;
            let dx = take_length(&mut map, "dx")?.unwrap_or(Length::Abs(0.0));
            let dy = take_length(&mut map, "dy")?.unwrap_or(Length::Abs(0.0));
            map.finish()?;
            Ok(FilterPrimitive::Offset { dx, dy })
        }
        "flood" => Ok(FilterPrimitive::Flood {
            color: scalar::parse_color(value, palette, path)?,
        }),
        "inner-glow" => {
            let mut map = Map::track(path, value)?;
            let width = take_length(&mut map, "width")?
                .ok_or_else(|| ThemeYamlError::at(map.at("width"), "inner-glow needs a width"))?;
            let std_dev = take_length(&mut map, "std_dev")?
                .ok_or_else(|| ThemeYamlError::at(map.at("std_dev"), "inner-glow needs std_dev"))?;
            let color = match map.take("color")? {
                Some(v) => scalar::parse_color(v, palette, &map.at("color"))?,
                None => crate::palette::ThemeColor::Ink,
            };
            map.finish()?;
            Ok(FilterPrimitive::InnerGlow {
                width,
                std_dev,
                color,
            })
        }
        "color-matrix" => {
            let values = parse_f32_list(value, path)?;
            let values: [f32; 20] = values.try_into().map_err(|v: Vec<f32>| {
                ThemeYamlError::at(
                    path,
                    format!("color-matrix takes 20 values, found {}", v.len()),
                )
            })?;
            Ok(FilterPrimitive::ColorMatrix {
                values: Box::new(values),
            })
        }
        "component-transfer" => parse_component_transfer(value, path),
        "convolve-matrix" => parse_convolve(value, path),
        "morphology" => {
            let mut map = Map::track(path, value)?;
            let word = map.take_str("operator")?.ok_or_else(|| {
                ThemeYamlError::at(map.at("operator"), "expected dilate or erode")
            })?;
            let operator = words::lookup(words::MORPHOLOGY_WORDS, word).ok_or_else(|| {
                ThemeYamlError::at(map.at("operator"), format!("unknown operator `{word}`"))
            })?;
            let radius = take_length(&mut map, "radius")?
                .ok_or_else(|| ThemeYamlError::at(map.at("radius"), "morphology needs a radius"))?;
            map.finish()?;
            Ok(FilterPrimitive::Morphology { operator, radius })
        }
        "turbulence" => parse_turbulence(value, path),
        "displacement-map" => {
            let mut map = Map::track(path, value)?;
            let input = match map.take("in2")? {
                Some(v) => parse_input(v, &map.at("in2"))?,
                None => FilterInput::SourceGraphic,
            };
            let scale = take_f32(&mut map, "scale")?.unwrap_or(0.0);
            let x_channel = take_channel(&mut map, "x-channel")?.unwrap_or(ChannelSelector::A);
            let y_channel = take_channel(&mut map, "y-channel")?.unwrap_or(ChannelSelector::A);
            map.finish()?;
            Ok(FilterPrimitive::DisplacementMap {
                input,
                scale,
                x_channel,
                y_channel,
            })
        }
        "tile" => Ok(FilterPrimitive::Tile),
        "image" => Ok(FilterPrimitive::Image {
            href: value::as_str(value, path)?.to_string(),
        }),
        "blend" => {
            let mut map = Map::track(path, value)?;
            let word = map
                .take_str("mode")?
                .ok_or_else(|| ThemeYamlError::at(map.at("mode"), "blend needs a mode"))?;
            let mode = words::lookup(words::BLEND_KEYWORD_WORDS, word).ok_or_else(|| {
                ThemeYamlError::at(map.at("mode"), format!("unknown blend mode `{word}`"))
            })?;
            let input = match map.take("in2")? {
                Some(v) => parse_input(v, &map.at("in2"))?,
                None => FilterInput::SourceGraphic,
            };
            map.finish()?;
            Ok(FilterPrimitive::Blend { mode, input })
        }
        "composite" => {
            let mut map = Map::track(path, value)?;
            let operator = parse_composite_operator(&mut map)?;
            let input = match map.take("in2")? {
                Some(v) => parse_input(v, &map.at("in2"))?,
                None => FilterInput::SourceGraphic,
            };
            map.finish()?;
            Ok(FilterPrimitive::Composite { operator, input })
        }
        "diffuse-lighting" => parse_lighting(value, path, true),
        "specular-lighting" => parse_lighting(value, path, false),
        // The forward-compat slot: an unrecognized primitive a newer
        // writer emitted, carried raw (`{tag: N, payload: [bytes]}`).
        "unknown" => {
            let mut map = Map::track(path, value)?;
            let tag = match map.take("tag")? {
                Some(v) => value::as_f64(v, &map.at("tag"))? as u64,
                None => {
                    return Err(ThemeYamlError::at(map.at("tag"), "unknown needs a tag"));
                }
            };
            let payload = match map.take("payload")? {
                Some(v) => parse_u8_list(v, &map.at("payload"))?,
                None => Vec::new(),
            };
            map.finish()?;
            Ok(FilterPrimitive::Unknown { tag, payload })
        }
        _ => parse_color_function(key, value, path),
    }
}

/// `shadow:` / `drop-shadow:` — either a mapping of named keys or a
/// four-item list `[dx, dy, std_dev, color]`.
fn parse_shadow(value: &Value, palette: &Palette, path: &str) -> Result<FilterPrimitive> {
    if let Value::Sequence(items) = value {
        if items.len() != 4 {
            return Err(ThemeYamlError::at(
                path,
                "a shadow list is [dx, dy, std_dev, color]",
            ));
        }
        let at = |i: usize| format!("{path}[{i}]");
        return Ok(FilterPrimitive::DropShadow {
            dx: scalar::parse_length(&items[0], &at(0))?,
            dy: scalar::parse_length(&items[1], &at(1))?,
            std_dev: scalar::parse_length(&items[2], &at(2))?,
            color: scalar::parse_color(&items[3], palette, &at(3))?,
        });
    }
    let mut map = Map::track(path, value)?;
    let dx = take_length(&mut map, "dx")?.unwrap_or(Length::Abs(0.0));
    let dy = take_length(&mut map, "dy")?.unwrap_or(Length::Abs(0.0));
    let std_dev = take_length(&mut map, "std_dev")?
        .ok_or_else(|| ThemeYamlError::at(map.at("std_dev"), "a shadow needs std_dev"))?;
    let color = match map.take("color")? {
        Some(v) => scalar::parse_color(v, palette, &map.at("color"))?,
        None => crate::palette::ThemeColor::Ink,
    };
    map.finish()?;
    Ok(FilterPrimitive::DropShadow {
        dx,
        dy,
        std_dev,
        color,
    })
}

/// A CSS color function key with a single fraction/angle argument.
fn parse_color_function(key: &str, value: &Value, path: &str) -> Result<FilterPrimitive> {
    let n = value::as_f64(value, path)? as f32;
    let f = match key {
        "brightness" => ColorFunction::Brightness(n),
        "contrast" => ColorFunction::Contrast(n),
        "grayscale" => ColorFunction::Grayscale(n),
        "hue-rotate" => ColorFunction::HueRotate(n),
        "invert" => ColorFunction::Invert(n),
        "opacity" => ColorFunction::Opacity(n),
        "saturate" => ColorFunction::Saturate(n),
        "sepia" => ColorFunction::Sepia(n),
        _ => unreachable!("FILTER_KEYS gates the dispatch"),
    };
    Ok(FilterPrimitive::ColorFunction(f))
}

fn parse_component_transfer(value: &Value, path: &str) -> Result<FilterPrimitive> {
    let mut map = Map::track(path, value)?;
    let mut channel = |key: &str| -> Result<Option<TransferFunction>> {
        match map.take(key)? {
            Some(v) => Ok(Some(parse_transfer(v, &map.at(key))?)),
            None => Ok(None),
        }
    };
    let r = channel("r")?;
    let g = channel("g")?;
    let b = channel("b")?;
    let a = channel("a")?;
    map.finish()?;
    Ok(FilterPrimitive::ComponentTransfer {
        channels: Box::new([r, g, b, a]),
    })
}

/// One transfer channel: `identity`, a list of table values, or
/// `{linear: [slope, intercept]}` / `{gamma: [amplitude, exponent, offset]}`.
fn parse_transfer(value: &Value, path: &str) -> Result<TransferFunction> {
    if let Value::String(s) = value {
        if s == "identity" {
            return Ok(TransferFunction::Identity);
        }
        return Err(ThemeYamlError::at(
            path,
            format!(
                "unknown transfer function `{s}` (expected identity, a table, linear, or gamma)"
            ),
        ));
    }
    if let Value::Sequence(_) = value {
        return Ok(TransferFunction::Table(parse_f32_list(value, path)?));
    }
    let mut map = Map::track(path, value)?;
    if let Some(v) = map.take("linear")? {
        let pair = parse_f32_list(v, &map.at("linear"))?;
        if pair.len() != 2 {
            return Err(ThemeYamlError::at(
                map.at("linear"),
                "linear takes [slope, intercept]",
            ));
        }
        map.finish()?;
        return Ok(TransferFunction::Linear {
            slope: pair[0],
            intercept: pair[1],
        });
    }
    if let Some(v) = map.take("gamma")? {
        let triple = parse_f32_list(v, &map.at("gamma"))?;
        if triple.len() != 3 {
            return Err(ThemeYamlError::at(
                map.at("gamma"),
                "gamma takes [amplitude, exponent, offset]",
            ));
        }
        map.finish()?;
        return Ok(TransferFunction::Gamma {
            amplitude: triple[0],
            exponent: triple[1],
            offset: triple[2],
        });
    }
    Err(ThemeYamlError::at(path, "expected linear or gamma"))
}

fn parse_convolve(value: &Value, path: &str) -> Result<FilterPrimitive> {
    let mut map = Map::track(path, value)?;
    let order = match map.take("order")? {
        Some(v) => {
            let pair = parse_u32_list(v, &map.at("order"))?;
            if pair.len() != 2 {
                return Err(ThemeYamlError::at(
                    map.at("order"),
                    "order takes [columns, rows]",
                ));
            }
            (pair[0], pair[1])
        }
        None => (3, 3),
    };
    let kernel = match map.take("kernel")? {
        Some(v) => parse_f32_list(v, &map.at("kernel"))?,
        None => {
            return Err(ThemeYamlError::at(
                map.at("kernel"),
                "convolve-matrix needs a kernel",
            ))
        }
    };
    if kernel.len() != (order.0 * order.1) as usize {
        return Err(ThemeYamlError::at(
            map.at("kernel"),
            format!(
                "kernel has {} values but order {}×{} wants {}",
                kernel.len(),
                order.0,
                order.1,
                order.0 * order.1
            ),
        ));
    }
    let divisor = take_f32(&mut map, "divisor")?;
    let bias = take_f32(&mut map, "bias")?.unwrap_or(0.0);
    map.finish()?;
    Ok(FilterPrimitive::ConvolveMatrix {
        order,
        kernel,
        divisor,
        bias,
    })
}

fn parse_turbulence(value: &Value, path: &str) -> Result<FilterPrimitive> {
    let mut map = Map::track(path, value)?;
    let kind = match map.take_str("kind")? {
        Some(w) => words::lookup(words::TURBULENCE_WORDS, w).ok_or_else(|| {
            ThemeYamlError::at(map.at("kind"), format!("unknown turbulence kind `{w}`"))
        })?,
        None => TurbulenceKind::Turbulence,
    };
    let base_frequency = match map.take("base_frequency")? {
        Some(v) => {
            let pair = parse_f32_list(v, &map.at("base_frequency"))?;
            if pair.len() != 2 {
                return Err(ThemeYamlError::at(
                    map.at("base_frequency"),
                    "base_frequency takes [x, y]",
                ));
            }
            (pair[0], pair[1])
        }
        None => (0.0, 0.0),
    };
    let num_octaves = match map.take("num_octaves")? {
        Some(v) => value::as_f64(v, &map.at("num_octaves"))? as u32,
        None => 1,
    };
    let seed = take_f32(&mut map, "seed")?.unwrap_or(0.0);
    map.finish()?;
    Ok(FilterPrimitive::Turbulence {
        kind,
        base_frequency,
        num_octaves,
        seed,
    })
}

fn parse_composite_operator(map: &mut Map<'_>) -> Result<CompositeOperator> {
    let word = map
        .take_str("operator")?
        .ok_or_else(|| ThemeYamlError::at(map.at("operator"), "composite needs an operator"))?;
    if word == "arithmetic" {
        let ks = match map.take("k")? {
            Some(v) => parse_f32_list(v, &map.at("k"))?,
            None => {
                return Err(ThemeYamlError::at(
                    map.at("k"),
                    "arithmetic takes k: [k1, k2, k3, k4]",
                ))
            }
        };
        if ks.len() != 4 {
            return Err(ThemeYamlError::at(
                map.at("k"),
                "arithmetic takes k: [k1, k2, k3, k4]",
            ));
        }
        return Ok(CompositeOperator::Arithmetic {
            k1: ks[0],
            k2: ks[1],
            k3: ks[2],
            k4: ks[3],
        });
    }
    words::lookup(words::COMPOSITE_WORDS, word)
        .ok_or_else(|| ThemeYamlError::at(map.at("operator"), format!("unknown operator `{word}`")))
}

/// The lighting primitives share their shape; `diffuse` picks which.
fn parse_lighting(value: &Value, path: &str, diffuse: bool) -> Result<FilterPrimitive> {
    let mut map = Map::track(path, value)?;
    let surface_scale = take_f32(&mut map, "surface_scale")?.unwrap_or(1.0);
    let light = match map.take("light")? {
        Some(v) => parse_light_source(v, &map.at("light"))?,
        None => LightSource::Distant {
            azimuth: 45.0,
            elevation: 45.0,
        },
    };
    if diffuse {
        let diffuse_constant = take_f32(&mut map, "diffuse_constant")?.unwrap_or(1.0);
        map.finish()?;
        Ok(FilterPrimitive::DiffuseLighting {
            surface_scale,
            diffuse_constant,
            light,
        })
    } else {
        let specular_constant = take_f32(&mut map, "specular_constant")?.unwrap_or(1.0);
        let specular_exponent = take_f32(&mut map, "specular_exponent")?.unwrap_or(1.0);
        map.finish()?;
        Ok(FilterPrimitive::SpecularLighting {
            surface_scale,
            specular_constant,
            specular_exponent,
            light,
        })
    }
}

/// A light source: `{distant: [azimuth, elevation]}`, `{point: [x, y, z]}`,
/// or `{spot: {x, y, z, points_at, specular_exponent, limiting_cone_angle}}`.
fn parse_light_source(value: &Value, path: &str) -> Result<LightSource> {
    let mut map = Map::track(path, value)?;
    if let Some(v) = map.take("distant")? {
        let pair = parse_f32_list(v, &map.at("distant"))?;
        if pair.len() != 2 {
            return Err(ThemeYamlError::at(
                map.at("distant"),
                "distant takes [azimuth, elevation]",
            ));
        }
        map.finish()?;
        return Ok(LightSource::Distant {
            azimuth: pair[0],
            elevation: pair[1],
        });
    }
    if let Some(v) = map.take("point")? {
        let xyz = parse_f32_list(v, &map.at("point"))?;
        if xyz.len() != 3 {
            return Err(ThemeYamlError::at(map.at("point"), "point takes [x, y, z]"));
        }
        map.finish()?;
        return Ok(LightSource::Point {
            x: xyz[0],
            y: xyz[1],
            z: xyz[2],
        });
    }
    if let Some(v) = map.take("spot")? {
        let spot_path = map.at("spot");
        let mut spot = Map::track(&spot_path, v)?;
        let xyz = |spot: &mut Map<'_>, key: &str| -> Result<f32> {
            take_f32(spot, key)?
                .ok_or_else(|| ThemeYamlError::at(spot.at(key), format!("spot needs {key}")))
        };
        let x = xyz(&mut spot, "x")?;
        let y = xyz(&mut spot, "y")?;
        let z = xyz(&mut spot, "z")?;
        let points_at = match spot.take("points_at")? {
            Some(v) => {
                let triple = parse_f32_list(v, &spot.at("points_at"))?;
                if triple.len() != 3 {
                    return Err(ThemeYamlError::at(
                        spot.at("points_at"),
                        "points_at takes [x, y, z]",
                    ));
                }
                (triple[0], triple[1], triple[2])
            }
            None => (0.0, 0.0, 0.0),
        };
        let specular_exponent = take_f32(&mut spot, "specular_exponent")?.unwrap_or(1.0);
        let limiting_cone_angle = take_f32(&mut spot, "limiting_cone_angle")?;
        spot.finish()?;
        map.finish()?;
        return Ok(LightSource::Spot {
            x,
            y,
            z,
            points_at,
            specular_exponent,
            limiting_cone_angle,
        });
    }
    Err(ThemeYamlError::at(path, "expected distant, point, or spot"))
}

/// An `in:` / `in2:` value: `source-graphic`, `source-alpha`, `previous`,
/// or the name of an earlier node.
fn parse_input(value: &Value, path: &str) -> Result<FilterInput> {
    let word = value::as_str(value, path)?;
    Ok(match word {
        "source-graphic" => FilterInput::SourceGraphic,
        "source-alpha" => FilterInput::SourceAlpha,
        "previous" => FilterInput::Previous,
        name => FilterInput::Reference(name.to_string()),
    })
}

// ─── call form ──────────────────────────────────────────────────────────────

/// The scalar call form: `name(args…)` — e.g. `blur(4pt)`,
/// `shadow(6pt, 10pt, 8pt, ink)`, `brightness(1.2)`.
fn parse_call(text: &str, palette: &Palette, path: &str) -> Result<Filter> {
    let open = text.find('(').ok_or_else(|| {
        ThemeYamlError::at(
            path,
            format!("expected a filter call like `blur(4pt)`, found `{text}`"),
        )
    })?;
    let name = text[..open].trim();
    let rest = &text[open..];
    if !rest.ends_with(')') {
        return Err(ThemeYamlError::at(path, "expected `)` at the end"));
    }
    let args = split_args(&rest[1..rest.len() - 1], path)?;
    let arg_path = |i: usize| format!("{path}.arg{}", i + 1);
    let length = |i: usize| -> Result<Length> {
        scalar::parse_length(&Value::String(args[i].to_string()), &arg_path(i))
    };
    let number = |i: usize| -> Result<f32> {
        args[i].trim().parse::<f32>().map_err(|_| {
            ThemeYamlError::at(
                arg_path(i),
                format!("expected a number, found `{}`", args[i]),
            )
        })
    };
    let arity = |want: usize| -> Result<()> {
        if args.len() != want {
            return Err(ThemeYamlError::at(
                path,
                format!("{name} takes {want} argument(s), found {}", args.len()),
            ));
        }
        Ok(())
    };

    match name {
        "blur" => {
            arity(1)?;
            Ok(Filter::blur(length(0)?))
        }
        "shadow" | "drop-shadow" => {
            arity(4)?;
            let color =
                scalar::parse_color(&Value::String(args[3].to_string()), palette, &arg_path(3))?;
            Ok(Filter::drop_shadow(
                length(0)?,
                length(1)?,
                length(2)?,
                color,
            ))
        }
        "drop-shadow-only" => {
            arity(4)?;
            let color =
                scalar::parse_color(&Value::String(args[3].to_string()), palette, &arg_path(3))?;
            Ok(Filter::Single(FilterPrimitive::DropShadowOnly {
                dx: length(0)?,
                dy: length(1)?,
                std_dev: length(2)?,
                color,
            }))
        }
        "glow" => {
            arity(2)?;
            let color =
                scalar::parse_color(&Value::String(args[1].to_string()), palette, &arg_path(1))?;
            Ok(Filter::glow(length(0)?, color))
        }
        "inner-glow" => {
            arity(3)?;
            let color =
                scalar::parse_color(&Value::String(args[2].to_string()), palette, &arg_path(2))?;
            Ok(Filter::inner_glow(length(0)?, length(1)?, color))
        }
        "brightness" => Ok(single_color(
            arity(1)?,
            ColorFunction::Brightness(number(0)?),
        )),
        "contrast" => Ok(single_color(arity(1)?, ColorFunction::Contrast(number(0)?))),
        "grayscale" | "greyscale" => Ok(single_color(
            arity(1)?,
            ColorFunction::Grayscale(number(0)?),
        )),
        "hue-rotate" => Ok(single_color(
            arity(1)?,
            ColorFunction::HueRotate(number(0)?),
        )),
        "invert" => Ok(single_color(arity(1)?, ColorFunction::Invert(number(0)?))),
        "opacity" => Ok(single_color(arity(1)?, ColorFunction::Opacity(number(0)?))),
        "saturate" => Ok(single_color(arity(1)?, ColorFunction::Saturate(number(0)?))),
        "sepia" => Ok(single_color(arity(1)?, ColorFunction::Sepia(number(0)?))),
        _ => Err(ThemeYamlError::at(
            path,
            format!("unknown filter call `{name}` (expected blur, shadow, or a color function)"),
        )),
    }
}

/// Wrap a parsed color function; the `arity` result is carried only for
/// its side effect of validating the argument count.
fn single_color(_: (), f: ColorFunction) -> Filter {
    Filter::Single(FilterPrimitive::ColorFunction(f))
}

/// Split a call's argument string on top-level commas. Nested calls
/// (a `mix(…)` color argument) keep their commas.
fn split_args<'a>(text: &'a str, path: &str) -> Result<Vec<&'a str>> {
    let mut args = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                args.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() || !args.is_empty() {
        args.push(tail);
    }
    if args.iter().any(|a| a.is_empty()) {
        return Err(ThemeYamlError::at(path, "empty argument"));
    }
    Ok(args)
}

// ─── small keyed-value helpers ──────────────────────────────────────────────

/// Take a key and parse it as a theme `Length`.
fn take_length(map: &mut Map<'_>, key: &str) -> Result<Option<Length>> {
    match map.take(key)? {
        Some(v) => Ok(Some(scalar::parse_length(v, &map.at(key))?)),
        None => Ok(None),
    }
}

/// Take a key and parse it as an `f32`.
fn take_f32(map: &mut Map<'_>, key: &str) -> Result<Option<f32>> {
    match map.take(key)? {
        Some(v) => Ok(Some(value::as_f64(v, &map.at(key))? as f32)),
        None => Ok(None),
    }
}

/// Take a key and parse it as a channel selector.
fn take_channel(map: &mut Map<'_>, key: &str) -> Result<Option<ChannelSelector>> {
    match map.take_str(key)? {
        Some(w) => words::lookup(words::CHANNEL_WORDS, w)
            .map(Some)
            .ok_or_else(|| ThemeYamlError::at(map.at(key), format!("unknown channel `{w}`"))),
        None => Ok(None),
    }
}

/// A YAML sequence of numbers as `f32`.
fn parse_f32_list(value: &Value, path: &str) -> Result<Vec<f32>> {
    let Value::Sequence(items) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of numbers"));
    };
    items
        .iter()
        .enumerate()
        .map(|(i, v)| Ok(value::as_f64(v, &format!("{path}[{i}]"))? as f32))
        .collect()
}

/// A YAML sequence of byte values.
fn parse_u8_list(value: &Value, path: &str) -> Result<Vec<u8>> {
    parse_u32_list(value, path)?
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            u8::try_from(n)
                .map_err(|_| ThemeYamlError::at(format!("{path}[{i}]"), "expected a byte (0–255)"))
        })
        .collect()
}

/// A YAML sequence of numbers as `u32`.
fn parse_u32_list(value: &Value, path: &str) -> Result<Vec<u32>> {
    let Value::Sequence(items) = value else {
        return Err(ThemeYamlError::at(path, "expected a list of numbers"));
    };
    items
        .iter()
        .enumerate()
        .map(|(i, v)| Ok(value::as_f64(v, &format!("{path}[{i}]"))? as u32))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::pt;
    use crate::palette::ThemeColor;

    fn parse(yaml: &str) -> Filter {
        let value: Value = serde_yaml::from_str(yaml).unwrap();
        parse_filter(&value, &Palette::default(), "filter")
            .unwrap_or_else(|e| panic!("{yaml}: {e}"))
    }

    #[test]
    fn call_form_blur() {
        assert_eq!(parse("'blur(4pt)'"), Filter::blur(pt(4.0)));
    }

    #[test]
    fn call_form_shadow_with_a_color_expression() {
        assert_eq!(
            parse("'shadow(6pt, 0.5 * 11pt, 8pt, ink)'"),
            Filter::drop_shadow(pt(6.0), pt(5.5), pt(8.0), ThemeColor::Ink)
        );
    }

    #[test]
    fn call_form_color_functions() {
        assert_eq!(
            parse("'grayscale(0.8)'"),
            Filter::Single(FilterPrimitive::ColorFunction(ColorFunction::Grayscale(
                0.8
            )))
        );
    }

    #[test]
    fn named_key_blur() {
        assert_eq!(parse("blur: 4pt"), Filter::blur(pt(4.0)));
    }

    #[test]
    fn named_key_shadow_mapping() {
        let yaml = "drop-shadow: {dx: 6pt, dy: 10pt, std_dev: 8pt, color: ink}";
        assert_eq!(
            parse(yaml),
            Filter::drop_shadow(pt(6.0), pt(10.0), pt(8.0), ThemeColor::Ink)
        );
    }

    #[test]
    fn shadow_list_form() {
        let yaml = "shadow: [6pt, 10pt, 8pt, ink]";
        assert_eq!(
            parse(yaml),
            Filter::drop_shadow(pt(6.0), pt(10.0), pt(8.0), ThemeColor::Ink)
        );
    }

    #[test]
    fn a_graph_parses_nodes_with_wiring() {
        let yaml = "\
- blur: 4pt
  in: source-alpha
  as: blurred
- composite: {operator: over, in2: blurred}
  in: source-graphic
";
        let Filter::Graph(graph) = parse(yaml) else {
            panic!("expected a graph");
        };
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.nodes[0].name.as_deref(), Some("blurred"));
        assert_eq!(graph.nodes[0].input, FilterInput::SourceAlpha);
        assert_eq!(graph.nodes[1].input, FilterInput::SourceGraphic);
        assert!(graph.output.is_none());
    }

    #[test]
    fn the_nodes_spelling_carries_a_named_output() {
        let yaml = "\
nodes:
  - blur: 4pt
    as: blurred
  - flood: paper
out: blurred
";
        let Filter::Graph(graph) = parse(yaml) else {
            panic!("expected a graph");
        };
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.output.as_deref(), Some("blurred"));
    }

    #[test]
    fn an_unknown_primitive_parses_its_tag_and_payload() {
        let yaml = "unknown: {tag: 42, payload: [0, 1, 2, 255]}";
        assert_eq!(
            parse(yaml),
            Filter::Single(FilterPrimitive::Unknown {
                tag: 42,
                payload: vec![0, 1, 2, 255]
            })
        );
        let too_big: Value = serde_yaml::from_str("unknown: {tag: 42, payload: [256]}").unwrap();
        assert!(parse_filter(&too_big, &Palette::default(), "filter").is_err());
    }

    #[test]
    fn the_named_key_glow_form() {
        assert_eq!(
            parse("glow: {std_dev: 4pt}"),
            Filter::glow(pt(4.0), ThemeColor::Ink)
        );
        assert_eq!(
            parse("glow: {std_dev: 4pt, color: paper}"),
            Filter::glow(pt(4.0), ThemeColor::Paper)
        );
        // A scalar value is a clear error, not a panic.
        let bad: Value = serde_yaml::from_str("glow: 4").unwrap();
        assert!(parse_filter(&bad, &Palette::default(), "filter").is_err());
    }

    #[test]
    fn convolve_matrix_checks_the_kernel_against_the_order() {
        let yaml = "convolve-matrix: {order: [3, 3], kernel: [1, 1, 1, 1, 1, 1, 1, 1, 1]}";
        assert!(matches!(
            parse(yaml),
            Filter::Single(FilterPrimitive::ConvolveMatrix { order: (3, 3), .. })
        ));
        let bad: Value =
            serde_yaml::from_str("convolve-matrix: {order: [3, 3], kernel: [1]}").unwrap();
        assert!(parse_filter(&bad, &Palette::default(), "filter").is_err());
    }

    #[test]
    fn structured_primitives_parse() {
        let cases = [
            "morphology: {operator: dilate, radius: 2pt}",
            "turbulence: {kind: fractal-noise, base_frequency: [0.1, 0.2], num_octaves: 3, seed: 7}",
            "displacement-map: {in2: source-alpha, scale: 10, x-channel: r, y-channel: g}",
            "tile: {}",
            "image: logo.png",
            "blend: {mode: multiply, in2: source-graphic}",
            "composite: {operator: arithmetic, k: [0, 1, 1, 0]}",
            "diffuse-lighting: {surface_scale: 2, diffuse_constant: 1, light: {distant: [45, 60]}}",
            "specular-lighting: {light: {point: [100, 100, 50]}}",
            "color-matrix: [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]",
            "component-transfer: {r: identity, g: [0, 0.5, 1], b: {linear: [2, 0.1]}, a: {gamma: [1, 2.2, 0]}}",
            "offset: {dx: 3pt, dy: 4pt}",
            "flood: paper",
        ];
        for yaml in cases {
            let _ = parse(yaml);
        }
    }

    #[test]
    fn unknown_keys_and_bad_calls_error() {
        let unknown: Value = serde_yaml::from_str("sparkle: 4").unwrap();
        assert!(parse_filter(&unknown, &Palette::default(), "filter").is_err());
        let bad_call: Value = serde_yaml::from_str("'blur(4pt, 5pt)'").unwrap();
        assert!(parse_filter(&bad_call, &Palette::default(), "filter").is_err());
    }
}
