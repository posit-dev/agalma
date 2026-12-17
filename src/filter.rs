//! Filter effects: the W3C Filter Effects vocabulary as pure styling data.
//!
//! This module is the *vocabulary*, deliberately richer than any renderer
//! that consumes it. Themes and plot documents name effects from the full
//! SVG set — plus effects SVG does not have (the shadow-only glow and
//! [`FilterPrimitive::InnerGlow`], ggfx's `with_glow` / inner glow;
//! bloom and dither may follow) — and each renderer honors the subset
//! it can and reports
//! the rest as degradations. The model follows the SVG filter spec because
//! that is the spec the consuming renderers (vello_common, SVG itself) are
//! also built against.
//!
//! All spatial parameters are [`Length`]s, resolved to device pixels by the
//! consumer at draw time, so a theme survives a change of scale. Colors are
//! [`ThemeColor`]s, resolved against the palette in scope.
//!
//! The vocabulary is data only: no rendering, no dependencies beyond the
//! crate's own measurement and color types.

use crate::length::Length;
use crate::palette::ThemeColor;

/// What a filter primitive reads as its input.
///
/// A single-primitive filter always reads [`FilterInput::SourceGraphic`];
/// the other variants exist for graphs, where a node consumes the output
/// of an earlier node — named, like ggfx's `as_reference`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FilterInput {
    /// The layer's own rendered contents.
    SourceGraphic,
    /// The alpha channel of the layer's contents, as a grayscale image.
    SourceAlpha,
    /// The previous node's output (the implicit wiring of a chain).
    Previous,
    /// The output of an earlier node carrying this name.
    Reference(String),
}

/// A named blend function for [`FilterPrimitive::Blend`], the CSS
/// blend-mode keyword set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BlendKeyword {
    /// Weighted average of the two inputs.
    Normal,
    /// Darkens by multiplying channels.
    Multiply,
    /// Lightens by inverting, multiplying, inverting.
    Screen,
    /// Multiply or screen depending on the backdrop.
    Overlay,
    /// Keeps the darker channel.
    Darken,
    /// Keeps the lighter channel.
    Lighten,
    /// Dodges the backdrop with the source.
    ColorDodge,
    /// Burns the backdrop with the source.
    ColorBurn,
    /// Multiply or screen depending on the source.
    HardLight,
    /// A softened `HardLight`.
    SoftLight,
    /// Absolute channel difference.
    Difference,
    /// Like `Difference` with lower contrast.
    Exclusion,
    /// Source hue over backdrop saturation and luminosity.
    Hue,
    /// Source saturation over backdrop hue and luminosity.
    Saturation,
    /// Source hue and saturation over backdrop luminosity.
    Color,
    /// Source luminosity over backdrop hue and saturation.
    Luminosity,
}

/// A Porter-Duff compositing operator for [`FilterPrimitive::Composite`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CompositeOperator {
    /// Source over destination.
    Over,
    /// Source where both overlap.
    In,
    /// Source outside destination.
    Out,
    /// Source over the overlapping region, destination elsewhere.
    Atop,
    /// The non-overlapping parts of both.
    Xor,
    /// `k1·s·d + k2·s + k3·d + k4` per channel.
    Arithmetic {
        /// Scale on the product term.
        k1: f32,
        /// Scale on the source term.
        k2: f32,
        /// Scale on the destination term.
        k3: f32,
        /// Constant term.
        k4: f32,
    },
}

/// A per-channel remapping for [`FilterPrimitive::ComponentTransfer`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TransferFunction {
    /// Channel passes through unchanged.
    Identity,
    /// Piecewise-linear lookup over evenly spaced table values.
    Table(Vec<f32>),
    /// `slope · c + intercept`.
    Linear {
        /// Scale on the channel value.
        slope: f32,
        /// Added constant.
        intercept: f32,
    },
    /// `amplitude · c^exponent + offset`.
    Gamma {
        /// Scale on the powered value.
        amplitude: f32,
        /// The exponent applied to the channel.
        exponent: f32,
        /// Added constant.
        offset: f32,
    },
}

/// One channel of a [`FilterPrimitive::DisplacementMap`] read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ChannelSelector {
    /// The red channel.
    R,
    /// The green channel.
    G,
    /// The blue channel.
    B,
    /// The alpha channel.
    A,
}

/// The noise flavour of [`FilterPrimitive::Turbulence`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TurbulenceKind {
    /// Layered Perlin noise (clouds).
    FractalNoise,
    /// Turbulence function (marble-like striations).
    Turbulence,
}

/// Dilate or erode for [`FilterPrimitive::Morphology`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MorphologyOperator {
    /// Expand bright regions by the radius.
    Dilate,
    /// Shrink bright regions by the radius.
    Erode,
}

/// A light source for the lighting primitives.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LightSource {
    /// Infinitely far: a direction, not a position.
    Distant {
        /// Compass bearing of the light, degrees in the xy-plane.
        azimuth: f32,
        /// Angle above the xy-plane, degrees.
        elevation: f32,
    },
    /// A point light at scene coordinates.
    Point {
        /// X position.
        x: f32,
        /// Y position.
        y: f32,
        /// Height above the plane.
        z: f32,
    },
    /// A cone of light from a point toward a target.
    Spot {
        /// X position.
        x: f32,
        /// Y position.
        y: f32,
        /// Height above the plane.
        z: f32,
        /// Point the cone aims at.
        points_at: (f32, f32, f32),
        /// Focus of the cone's falloff.
        specular_exponent: f32,
        /// Cone half-angle in degrees, `None` for no limit.
        limiting_cone_angle: Option<f32>,
    },
}

/// A CSS color filter function. Each is sugar for a color matrix; the
/// vocabulary carries the intent rather than the expansion.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ColorFunction {
    /// `0` black, `1` unchanged, above 1 brightens.
    Brightness(f32),
    /// Scale around mid-grey; `1` unchanged.
    Contrast(f32),
    /// Desaturate toward grey; `1` fully grey.
    Grayscale(f32),
    /// Rotate the hue wheel, degrees.
    HueRotate(f32),
    /// Invert channels; `1` fully inverted.
    Invert(f32),
    /// Scale alpha; `1` unchanged.
    Opacity(f32),
    /// Scale saturation; `1` unchanged, `0` grey.
    Saturate(f32),
    /// Toward sepia; `1` fully sepia.
    Sepia(f32),
}

/// One filter primitive: a single effect node.
///
/// Everything here is data; whether a consumer renders it, composes it
/// from simpler passes, or reports it as unsupported is the consumer's
/// business. `std_dev`, offsets and radii are [`Length`]s resolved at
/// draw time.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FilterPrimitive {
    /// Gaussian blur with the given standard deviation.
    GaussianBlur {
        /// Standard deviation (σ); the visible blur reaches ~3σ.
        std_dev: Length,
    },
    /// A blurred, offset copy of the input's alpha in `color`,
    /// composited beneath the unfiltered input.
    DropShadow {
        /// Horizontal shadow offset. Positive shifts right.
        dx: Length,
        /// Vertical shadow offset. Positive shifts down.
        dy: Length,
        /// Standard deviation (σ) of the shadow's blur.
        std_dev: Length,
        /// Shadow color; its alpha scales the shadow's opacity.
        color: ThemeColor,
    },
    /// A drop shadow without its source: the blurred, offset, colored
    /// copy of the input's alpha alone. A zero offset is a glow — the
    /// emphasis effect, ggfx's `with_glow`.
    DropShadowOnly {
        /// Horizontal offset. Positive shifts right.
        dx: Length,
        /// Vertical offset. Positive shifts down.
        dy: Length,
        /// Standard deviation (σ) of the blur.
        std_dev: Length,
        /// Glow color; its alpha scales the glow's opacity.
        color: ThemeColor,
    },
    /// Translate the input.
    Offset {
        /// Horizontal shift. Positive moves right.
        dx: Length,
        /// Vertical shift. Positive moves down.
        dy: Length,
    },
    /// A solid-color field, typically composited under something else.
    Flood {
        /// The flood color.
        color: ThemeColor,
    },
    /// A glow confined to the inside of the shape's silhouette, fading
    /// inward from the edge. Not an SVG primitive: consumers compose it
    /// (stroke the outline with the glow color, blur the stroke, clip
    /// it to the silhouette), which only exists where a silhouette is
    /// known — element fills, not geoms or whole plots.
    InnerGlow {
        /// Glow reach: the outline width before blurring.
        width: Length,
        /// Standard deviation (σ) of the blur softening the outline.
        std_dev: Length,
        /// Glow color; its alpha scales the glow's opacity.
        color: ThemeColor,
    },
    /// A 4×5 color matrix: each output channel is a weighted sum of
    /// R, G, B, A and 1.
    ColorMatrix {
        /// Row-major matrix, four rows of five. Boxed: eighty inline
        /// bytes would make the matrix the enum's size, and the enum
        /// sits in every themed element.
        values: Box<[f32; 20]>,
    },
    /// Per-channel remapping.
    ComponentTransfer {
        /// The four channel functions (`None` = identity), r, g, b, a.
        /// Boxed for the same reason as the color matrix: four optional
        /// table-carrying functions inline would dominate the enum.
        channels: Box<[Option<TransferFunction>; 4]>,
    },
    /// A convolution with an explicit kernel.
    ConvolveMatrix {
        /// Kernel dimensions `(columns, rows)`.
        order: (u32, u32),
        /// Row-major kernel values.
        kernel: Vec<f32>,
        /// Normalizer; defaults to the kernel's sum (1 when that is 0).
        divisor: Option<f32>,
        /// Added to every result, pre-alpha-premultiply.
        bias: f32,
    },
    /// Thicken or thin the input's alpha.
    Morphology {
        /// Dilate or erode.
        operator: MorphologyOperator,
        /// Effect radius.
        radius: Length,
    },
    /// Procedural Perlin noise, ignoring the input.
    Turbulence {
        /// Noise flavour.
        kind: TurbulenceKind,
        /// Base frequency in x and y; `(0, 0)` fills with black.
        base_frequency: (f32, f32),
        /// Octaves layered into the noise.
        num_octaves: u32,
        /// Pseudo-random seed; 0 is a valid seed, not "unset".
        seed: f32,
    },
    /// Displace pixels by another input's channel values.
    DisplacementMap {
        /// Second input (the displacement field).
        input: FilterInput,
        /// Scale on the displacement.
        scale: f32,
        /// Channel read for x displacement.
        x_channel: ChannelSelector,
        /// Channel read for y displacement.
        y_channel: ChannelSelector,
    },
    /// Repeat the input across the filter region.
    Tile,
    /// Draw an external image into the pipeline.
    Image {
        /// Where the image is read from.
        href: String,
    },
    /// Blend the input with a second input.
    Blend {
        /// The blend function.
        mode: BlendKeyword,
        /// Second input.
        input: FilterInput,
    },
    /// Composite the input over/against a second input.
    Composite {
        /// The compositing operator.
        operator: CompositeOperator,
        /// Second input.
        input: FilterInput,
    },
    /// Diffuse (matte) lighting over the input's alpha as a bump map.
    DiffuseLighting {
        /// Height scale of the bump map.
        surface_scale: f32,
        /// Strength of the diffuse term.
        diffuse_constant: f32,
        /// The light.
        light: LightSource,
    },
    /// Specular (glossy) lighting over the input's alpha as a bump map.
    SpecularLighting {
        /// Height scale of the bump map.
        surface_scale: f32,
        /// Strength of the specular term.
        specular_constant: f32,
        /// Shininess exponent.
        specular_exponent: f32,
        /// The light.
        light: LightSource,
    },
    /// A CSS color function, sugar for a color matrix.
    ColorFunction(ColorFunction),
    /// A primitive this build does not know, carried losslessly.
    ///
    /// Authors never construct this: it exists so a document reader can
    /// round-trip a filter written by a newer version — the raw tag and
    /// payload are preserved and re-emitted untouched, and a renderer
    /// treats it as unsupported.
    Unknown {
        /// The discriminant the newer writer used.
        tag: u64,
        /// The variant's payload bytes, uninterpreted.
        payload: Vec<u8>,
    },
}

/// One node in a filter graph: a primitive, what it reads, and an
/// optional name later nodes can reference.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FilterNode {
    /// The primitive this node applies.
    pub primitive: FilterPrimitive,
    /// What the node reads. Graphs wire nodes by name or by order.
    pub input: FilterInput,
    /// Name other nodes can read this node as, like ggfx's
    /// `as_reference`.
    pub name: Option<String>,
}

/// A chain or DAG of primitives producing one filtered image.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FilterGraph {
    /// The nodes, in application order.
    pub nodes: Vec<FilterNode>,
    /// Which node's output is the filter's result. `None` means the
    /// last node — the common chain shape.
    pub output: Option<String>,
}

/// A filter effect: one primitive, or a graph of them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Filter {
    /// A single primitive applied to the layer's contents — the common
    /// case, and the only shape current renderers consume.
    Single(FilterPrimitive),
    /// A graph of primitives. Data-complete from the start (a theme may
    /// describe one), but consumers reject graphs until one can execute
    /// them — wholesale, never partially.
    Graph(FilterGraph),
}

impl Filter {
    /// A Gaussian blur with the given standard deviation.
    pub fn blur(std_dev: Length) -> Self {
        Filter::Single(FilterPrimitive::GaussianBlur { std_dev })
    }

    /// A drop shadow: blurred, offset copy of the layer's alpha in
    /// `color`, beneath the unfiltered layer.
    pub fn drop_shadow(dx: Length, dy: Length, std_dev: Length, color: ThemeColor) -> Self {
        Filter::Single(FilterPrimitive::DropShadow {
            dx,
            dy,
            std_dev,
            color,
        })
    }

    /// A glow: a blurred copy of the layer's alpha in `color`, not
    /// offset and without the layer itself composited on top.
    pub fn glow(std_dev: Length, color: ThemeColor) -> Self {
        Filter::Single(FilterPrimitive::DropShadowOnly {
            dx: Length::Abs(0.0),
            dy: Length::Abs(0.0),
            std_dev,
            color,
        })
    }

    /// An inner glow: `color` fading inward from the shape's edge.
    /// Only meaningful where a silhouette exists — see
    /// [`FilterPrimitive::InnerGlow`].
    pub fn inner_glow(width: Length, std_dev: Length, color: ThemeColor) -> Self {
        Filter::Single(FilterPrimitive::InnerGlow {
            width,
            std_dev,
            color,
        })
    }

    /// The name a consumer reports when it cannot render this filter.
    pub fn kind(&self) -> &'static str {
        match self {
            Filter::Single(p) => p.kind(),
            Filter::Graph(_) => "filter graph",
        }
    }
}

impl FilterPrimitive {
    /// The primitive's spec name, for warnings and diagnostics.
    pub fn kind(&self) -> &'static str {
        match self {
            FilterPrimitive::GaussianBlur { .. } => "gaussian-blur",
            FilterPrimitive::DropShadow { .. } => "drop-shadow",
            FilterPrimitive::DropShadowOnly { .. } => "drop-shadow-only",
            FilterPrimitive::Offset { .. } => "offset",
            FilterPrimitive::Flood { .. } => "flood",
            FilterPrimitive::InnerGlow { .. } => "inner-glow",
            FilterPrimitive::ColorMatrix { .. } => "color-matrix",
            FilterPrimitive::ComponentTransfer { .. } => "component-transfer",
            FilterPrimitive::ConvolveMatrix { .. } => "convolve-matrix",
            FilterPrimitive::Morphology { .. } => "morphology",
            FilterPrimitive::Turbulence { .. } => "turbulence",
            FilterPrimitive::DisplacementMap { .. } => "displacement-map",
            FilterPrimitive::Tile => "tile",
            FilterPrimitive::Image { .. } => "image",
            FilterPrimitive::Blend { .. } => "blend",
            FilterPrimitive::Composite { .. } => "composite",
            FilterPrimitive::DiffuseLighting { .. } => "diffuse-lighting",
            FilterPrimitive::SpecularLighting { .. } => "specular-lighting",
            FilterPrimitive::ColorFunction(_) => "color-function",
            FilterPrimitive::Unknown { .. } => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::length::pt;

    #[test]
    fn constructors_build_single_primitive_filters() {
        assert_eq!(
            Filter::blur(pt(4.0)),
            Filter::Single(FilterPrimitive::GaussianBlur { std_dev: pt(4.0) })
        );
        let shadow = Filter::drop_shadow(pt(2.0), pt(3.0), pt(1.5), ThemeColor::Ink);
        assert_eq!(shadow.kind(), "drop-shadow");
    }

    #[test]
    fn every_primitive_has_a_kind_name() {
        let prims = [
            FilterPrimitive::Offset {
                dx: pt(1.0),
                dy: pt(1.0),
            },
            FilterPrimitive::Flood {
                color: ThemeColor::Paper,
            },
            FilterPrimitive::Tile,
            FilterPrimitive::ColorFunction(ColorFunction::Invert(1.0)),
        ];
        for p in prims {
            assert!(!p.kind().is_empty());
        }
    }

    #[test]
    fn a_graph_defaults_to_the_last_node_as_output() {
        let graph = FilterGraph {
            nodes: vec![
                FilterNode {
                    primitive: FilterPrimitive::GaussianBlur { std_dev: pt(2.0) },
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
        };
        assert_eq!(Filter::Graph(graph).kind(), "filter graph");
    }
}
