//! The `filter` field's export spelling — the inverse of
//! `yaml/filter.rs`'s grammar. Single primitives spell as calls where
//! one exists (`blur(4pt)`, `shadow(…)`), otherwise as inline flow
//! mappings; graphs spell as sequences of node mappings.

use super::scalar::{color_str, fmt_length, fmt_num32, yaml_str};
use crate::filter::*;
use crate::length::Length;

/// A filter as its YAML value.
pub(super) fn filter_str(filter: &Filter) -> String {
    match filter {
        Filter::Single(p) => primitive_str(p),
        Filter::Graph(graph) => {
            let nodes: Vec<String> = graph
                .nodes
                .iter()
                .map(|node| {
                    let mut parts = vec![primitive_entry(&node.primitive)];
                    if node.input != FilterInput::Previous {
                        parts.push(format!("in: {}", input_str(&node.input)));
                    }
                    if let Some(name) = &node.name {
                        parts.push(format!("as: {}", yaml_str(name)));
                    }
                    format!("{{ {} }}", parts.join(", "))
                })
                .collect();
            let nodes = nodes.join(", ");
            match &graph.output {
                // The chain shape spells as a bare sequence; a named
                // output needs the `nodes:` / `out:` mapping.
                None => format!("[{nodes}]"),
                Some(out) => format!("{{nodes: [{nodes}], out: {}}}", yaml_str(out)),
            }
        }
    }
}

/// A primitive as a `key: value` map entry — the graph-node spelling,
/// and the fallback for single primitives with no call form.
fn primitive_entry(p: &FilterPrimitive) -> String {
    let inner = primitive_str(p);
    match p {
        // `primitive_str`'s call forms have named-key counterparts the
        // parser also accepts; use them inside a map.
        FilterPrimitive::GaussianBlur { std_dev } => format!("blur: {}", fmt_length(*std_dev)),
        FilterPrimitive::DropShadow {
            dx,
            dy,
            std_dev,
            color,
        } => format!(
            "shadow: [{}, {}, {}, {}]",
            fmt_length(*dx),
            fmt_length(*dy),
            fmt_length(*std_dev),
            color_str(color)
        ),
        FilterPrimitive::ColorFunction(f) => {
            let (name, v) = match f {
                ColorFunction::Brightness(v) => ("brightness", v),
                ColorFunction::Contrast(v) => ("contrast", v),
                ColorFunction::Grayscale(v) => ("grayscale", v),
                ColorFunction::HueRotate(v) => ("hue-rotate", v),
                ColorFunction::Invert(v) => ("invert", v),
                ColorFunction::Opacity(v) => ("opacity", v),
                ColorFunction::Saturate(v) => ("saturate", v),
                ColorFunction::Sepia(v) => ("sepia", v),
            };
            format!("{name}: {}", fmt_num32(*v))
        }
        FilterPrimitive::DropShadowOnly {
            dx,
            dy,
            std_dev,
            color,
        } => format!(
            "drop-shadow-only: [{}, {}, {}, {}]",
            fmt_length(*dx),
            fmt_length(*dy),
            fmt_length(*std_dev),
            color_str(color)
        ),
        FilterPrimitive::InnerGlow {
            width,
            std_dev,
            color,
        } => format!(
            "inner-glow: {{width: {}, std_dev: {}, color: {}}}",
            fmt_length(*width),
            fmt_length(*std_dev),
            color_str(color)
        ),
        // Map-form primitives are already `{key: value}`; strip the
        // outer braces.
        _ => inner[1..inner.len() - 1].to_string(),
    }
}

/// An input spelling: the keywords, or a bare name for a reference.
fn input_str(input: &FilterInput) -> String {
    match input {
        FilterInput::SourceGraphic => "source-graphic".into(),
        FilterInput::SourceAlpha => "source-alpha".into(),
        FilterInput::Previous => "previous".into(),
        FilterInput::Reference(name) => yaml_str(name),
    }
}

/// A primitive as its YAML value: call form for the common cases,
/// one-key flow mapping for the rest.
fn primitive_str(p: &FilterPrimitive) -> String {
    let num = |v: &f32| fmt_num32(*v);
    match p {
        FilterPrimitive::GaussianBlur { std_dev } => format!("blur({})", fmt_length(*std_dev)),
        FilterPrimitive::DropShadow {
            dx,
            dy,
            std_dev,
            color,
        } => format!(
            "shadow({}, {}, {}, {})",
            fmt_length(*dx),
            fmt_length(*dy),
            fmt_length(*std_dev),
            color_str(color)
        ),
        FilterPrimitive::DropShadowOnly {
            dx,
            dy,
            std_dev,
            color,
        } if matches!(
            (dx, dy),
            (Length::Abs(x), Length::Abs(y)) if *x == 0.0 && *y == 0.0
        ) =>
        {
            // A zero-offset shadow-only is a glow; spell it as one.
            format!("glow({}, {})", fmt_length(*std_dev), color_str(color))
        }
        FilterPrimitive::DropShadowOnly {
            dx,
            dy,
            std_dev,
            color,
        } => format!(
            "drop-shadow-only({}, {}, {}, {})",
            fmt_length(*dx),
            fmt_length(*dy),
            fmt_length(*std_dev),
            color_str(color)
        ),
        FilterPrimitive::InnerGlow {
            width,
            std_dev,
            color,
        } => format!(
            "inner-glow({}, {}, {})",
            fmt_length(*width),
            fmt_length(*std_dev),
            color_str(color)
        ),
        FilterPrimitive::ColorFunction(f) => {
            let (name, v) = match f {
                ColorFunction::Brightness(v) => ("brightness", v),
                ColorFunction::Contrast(v) => ("contrast", v),
                ColorFunction::Grayscale(v) => ("grayscale", v),
                ColorFunction::HueRotate(v) => ("hue-rotate", v),
                ColorFunction::Invert(v) => ("invert", v),
                ColorFunction::Opacity(v) => ("opacity", v),
                ColorFunction::Saturate(v) => ("saturate", v),
                ColorFunction::Sepia(v) => ("sepia", v),
            };
            format!("{name}({})", fmt_num32(*v))
        }
        FilterPrimitive::Offset { dx, dy } => format!(
            "{{offset: {{dx: {}, dy: {}}}}}",
            fmt_length(*dx),
            fmt_length(*dy)
        ),
        FilterPrimitive::Flood { color } => format!("{{flood: {}}}", color_str(color)),
        FilterPrimitive::ColorMatrix { values } => {
            let parts: Vec<String> = values.iter().map(num).collect();
            format!("{{color-matrix: [{}]}}", parts.join(", "))
        }
        FilterPrimitive::ComponentTransfer { channels } => {
            let names = ["r", "g", "b", "a"];
            let parts: Vec<String> = channels
                .iter()
                .zip(names)
                .filter_map(|(f, name)| f.as_ref().map(|f| format!("{name}: {}", transfer_str(f))))
                .collect();
            format!("{{component-transfer: {{{}}}}}", parts.join(", "))
        }
        FilterPrimitive::ConvolveMatrix {
            order,
            kernel,
            divisor,
            bias,
        } => {
            let kernel: Vec<String> = kernel.iter().map(num).collect();
            let mut out = format!(
                "{{convolve-matrix: {{order: [{}, {}], kernel: [{}]",
                order.0,
                order.1,
                kernel.join(", ")
            );
            if let Some(d) = divisor {
                out.push_str(&format!(", divisor: {}", fmt_num32(*d)));
            }
            if *bias != 0.0 {
                out.push_str(&format!(", bias: {}", fmt_num32(*bias)));
            }
            format!("{out}}}}}")
        }
        FilterPrimitive::Morphology { operator, radius } => {
            let op = match operator {
                MorphologyOperator::Dilate => "dilate",
                MorphologyOperator::Erode => "erode",
            };
            format!(
                "{{morphology: {{operator: {op}, radius: {}}}}}",
                fmt_length(*radius)
            )
        }
        FilterPrimitive::Turbulence {
            kind,
            base_frequency,
            num_octaves,
            seed,
        } => {
            let kind = match kind {
                TurbulenceKind::FractalNoise => "fractal-noise",
                TurbulenceKind::Turbulence => "turbulence",
            };
            format!(
                "{{turbulence: {{kind: {kind}, base_frequency: [{}, {}], num_octaves: {num_octaves}, seed: {}}}}}",
                num(&base_frequency.0),
                num(&base_frequency.1),
                num(seed)
            )
        }
        FilterPrimitive::DisplacementMap {
            input,
            scale,
            x_channel,
            y_channel,
        } => {
            let ch = |c: &ChannelSelector| match c {
                ChannelSelector::R => "r",
                ChannelSelector::G => "g",
                ChannelSelector::B => "b",
                ChannelSelector::A => "a",
            };
            format!(
                "{{displacement-map: {{in2: {}, scale: {}, x-channel: {}, y-channel: {}}}}}",
                input_str(input),
                num(scale),
                ch(x_channel),
                ch(y_channel)
            )
        }
        FilterPrimitive::Tile => "{tile: {}}".into(),
        FilterPrimitive::Image { href } => format!("{{image: {}}}", yaml_str(href)),
        FilterPrimitive::Blend { mode, input } => {
            let mode = blend_word(*mode);
            format!(
                "{{blend: {{mode: {mode}, in2: {}}}}}",
                input_str(input)
            )
        }
        FilterPrimitive::Composite { operator, input } => {
            let op = match operator {
                CompositeOperator::Over => "over".to_string(),
                CompositeOperator::In => "in".to_string(),
                CompositeOperator::Out => "out".to_string(),
                CompositeOperator::Atop => "atop".to_string(),
                CompositeOperator::Xor => "xor".to_string(),
                CompositeOperator::Arithmetic { k1, k2, k3, k4 } => format!(
                    "arithmetic, k: [{}, {}, {}, {}]",
                    num(k1),
                    num(k2),
                    num(k3),
                    num(k4)
                ),
            };
            format!("{{composite: {{operator: {op}, in2: {}}}}}", input_str(input))
        }
        FilterPrimitive::DiffuseLighting {
            surface_scale,
            diffuse_constant,
            light,
        } => format!(
            "{{diffuse-lighting: {{surface_scale: {}, diffuse_constant: {}, light: {}}}}}",
            num(surface_scale),
            num(diffuse_constant),
            light_str(light)
        ),
        FilterPrimitive::SpecularLighting {
            surface_scale,
            specular_constant,
            specular_exponent,
            light,
        } => format!(
            "{{specular-lighting: {{surface_scale: {}, specular_constant: {}, specular_exponent: {}, light: {}}}}}",
            num(surface_scale),
            num(specular_constant),
            num(specular_exponent),
            light_str(light)
        ),
        FilterPrimitive::Unknown { tag, payload } => {
            if payload.is_empty() {
                format!("{{unknown: {{tag: {tag}}}}}")
            } else {
                let bytes: Vec<String> = payload.iter().map(u8::to_string).collect();
                format!("{{unknown: {{tag: {tag}, payload: [{}]}}}}", bytes.join(", "))
            }
        }
    }
}

/// A transfer channel's spelling.
fn transfer_str(f: &TransferFunction) -> String {
    match f {
        TransferFunction::Identity => "identity".into(),
        TransferFunction::Table(values) => {
            let parts: Vec<String> = values.iter().map(|v| fmt_num32(*v)).collect();
            format!("[{}]", parts.join(", "))
        }
        TransferFunction::Linear { slope, intercept } => format!(
            "{{linear: [{}, {}]}}",
            fmt_num32(*slope),
            fmt_num32(*intercept)
        ),
        TransferFunction::Gamma {
            amplitude,
            exponent,
            offset,
        } => format!(
            "{{gamma: [{}, {}, {}]}}",
            fmt_num32(*amplitude),
            fmt_num32(*exponent),
            fmt_num32(*offset)
        ),
    }
}

/// A light source's spelling.
fn light_str(light: &LightSource) -> String {
    match light {
        LightSource::Distant { azimuth, elevation } => format!(
            "{{distant: [{}, {}]}}",
            fmt_num32(*azimuth),
            fmt_num32(*elevation)
        ),
        LightSource::Point { x, y, z } => format!(
            "{{point: [{}, {}, {}]}}",
            fmt_num32(*x),
            fmt_num32(*y),
            fmt_num32(*z)
        ),
        LightSource::Spot {
            x,
            y,
            z,
            points_at,
            specular_exponent,
            limiting_cone_angle,
        } => {
            let mut out = format!(
                "{{spot: {{x: {}, y: {}, z: {}, points_at: [{}, {}, {}], specular_exponent: {}",
                fmt_num32(*x),
                fmt_num32(*y),
                fmt_num32(*z),
                fmt_num32(points_at.0),
                fmt_num32(points_at.1),
                fmt_num32(points_at.2),
                fmt_num32(*specular_exponent)
            );
            if let Some(a) = limiting_cone_angle {
                out.push_str(&format!(", limiting_cone_angle: {}", fmt_num32(*a)));
            }
            format!("{out}}}}}")
        }
    }
}

/// A blend mode's keyword.
fn blend_word(mode: BlendKeyword) -> &'static str {
    match mode {
        BlendKeyword::Normal => "normal",
        BlendKeyword::Multiply => "multiply",
        BlendKeyword::Screen => "screen",
        BlendKeyword::Overlay => "overlay",
        BlendKeyword::Darken => "darken",
        BlendKeyword::Lighten => "lighten",
        BlendKeyword::ColorDodge => "color-dodge",
        BlendKeyword::ColorBurn => "color-burn",
        BlendKeyword::HardLight => "hard-light",
        BlendKeyword::SoftLight => "soft-light",
        BlendKeyword::Difference => "difference",
        BlendKeyword::Exclusion => "exclusion",
        BlendKeyword::Hue => "hue",
        BlendKeyword::Saturation => "saturation",
        BlendKeyword::Color => "color",
        BlendKeyword::Luminosity => "luminosity",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::pt;
    use crate::palette::{Palette, ThemeColor};

    /// The export spelling parses back to the same filter.
    fn round_trips(filter: Filter) {
        let yaml = filter_str(&filter);
        let value: serde_yaml::Value = match serde_yaml::from_str(&yaml) {
            Ok(v) => v,
            Err(e) => panic!("{yaml}: {e}"),
        };
        // The call form needs quoting in raw YAML; parse via the value.
        let back = crate::yaml::filter::parse_filter(&value, &Palette::default(), "filter")
            .unwrap_or_else(|e| panic!("{yaml}: {e}"));
        assert_eq!(back, filter, "spelled as {yaml}");
    }

    #[test]
    fn common_filters_round_trip_spelling() {
        round_trips(Filter::blur(pt(4.0)));
        round_trips(Filter::drop_shadow(
            pt(6.0),
            pt(10.0),
            pt(8.0),
            ThemeColor::Ink,
        ));
        round_trips(Filter::Single(FilterPrimitive::ColorFunction(
            ColorFunction::Grayscale(0.8),
        )));
        round_trips(Filter::glow(pt(4.0), ThemeColor::Ink));
        round_trips(Filter::Single(FilterPrimitive::DropShadowOnly {
            dx: pt(2.0),
            dy: pt(3.0),
            std_dev: pt(1.5),
            color: ThemeColor::Ink,
        }));
        round_trips(Filter::Single(FilterPrimitive::Morphology {
            operator: MorphologyOperator::Erode,
            radius: pt(2.0),
        }));
        round_trips(Filter::Single(FilterPrimitive::ComponentTransfer {
            channels: Box::new([
                Some(TransferFunction::Linear {
                    slope: 2.0,
                    intercept: 0.1,
                }),
                None,
                None,
                Some(TransferFunction::Identity),
            ]),
        }));
        round_trips(Filter::Single(FilterPrimitive::SpecularLighting {
            surface_scale: 2.0,
            specular_constant: 1.0,
            specular_exponent: 4.0,
            light: LightSource::Point {
                x: 100.0,
                y: 100.0,
                z: 50.0,
            },
        }));
        round_trips(Filter::Graph(FilterGraph {
            nodes: vec![
                FilterNode {
                    primitive: FilterPrimitive::GaussianBlur { std_dev: pt(4.0) },
                    input: FilterInput::SourceAlpha,
                    name: Some("blurred".into()),
                },
                FilterNode {
                    primitive: FilterPrimitive::Composite {
                        operator: CompositeOperator::Over,
                        input: FilterInput::Reference("blurred".into()),
                    },
                    input: FilterInput::SourceGraphic,
                    name: None,
                },
            ],
            output: None,
        }));
    }

    #[test]
    fn a_graph_with_a_named_output_round_trips() {
        round_trips(Filter::Graph(FilterGraph {
            nodes: vec![
                FilterNode {
                    primitive: FilterPrimitive::GaussianBlur { std_dev: pt(4.0) },
                    input: FilterInput::SourceAlpha,
                    name: Some("blurred".into()),
                },
                FilterNode {
                    primitive: FilterPrimitive::Flood {
                        color: ThemeColor::Accent,
                    },
                    input: FilterInput::SourceGraphic,
                    name: Some("wash".into()),
                },
            ],
            output: Some("blurred".into()),
        }));
    }

    #[test]
    fn an_unknown_primitive_round_trips_untouched() {
        round_trips(Filter::Single(FilterPrimitive::Unknown {
            tag: 42,
            payload: vec![0, 1, 2, 255],
        }));
        round_trips(Filter::Single(FilterPrimitive::Unknown {
            tag: 7,
            payload: Vec::new(),
        }));
    }

    #[test]
    fn awkward_names_and_hrefs_round_trip_quoted() {
        round_trips(Filter::Single(FilterPrimitive::Image {
            href: "assets/logo, v2 #final.png".into(),
        }));
        round_trips(Filter::Graph(FilterGraph {
            nodes: vec![
                FilterNode {
                    primitive: FilterPrimitive::Tile,
                    input: FilterInput::Previous,
                    name: Some("my node".into()),
                },
                FilterNode {
                    primitive: FilterPrimitive::Blend {
                        mode: BlendKeyword::Multiply,
                        input: FilterInput::Reference("my node".into()),
                    },
                    input: FilterInput::SourceGraphic,
                    name: None,
                },
            ],
            output: Some("my node".into()),
        }));
    }
}
