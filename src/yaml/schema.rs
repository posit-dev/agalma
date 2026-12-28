//! JSON Schema generation for the theme YAML format: a draft-07
//! schema that editors embedding yaml-language-server (VS Code,
//! Positron, Neovim) use for linting, hover and autocomplete on
//! theme documents.
//!
//! The tree mirrors the loader's section parsers — the root
//! document, `palette`, the three element types and their slot
//! wrappers, the cascade containers, and the `plot` subtree — and
//! the keyword enums come from the same `words` tables the loader
//! and exporter share, so a keyword added there appears in the
//! schema on the next regeneration.
//!
//! The scalar micro-grammars (lengths, colors, margins, linetypes)
//! are validated with deliberately permissive patterns: they catch
//! malformed scalars without reimplementing the hand-rolled parsers
//! in `scalar`, which remain the authority. Semantic rules — named
//! color resolution, `extends` chains, blank-expansion conflicts —
//! are outside what a schema can express and stay loader errors.

use std::fmt::Write as _;

use super::words;

// ─── A minimal JSON value ───────────────────────────────────────────

/// A JSON value. Objects preserve insertion order, so the emitted
/// schema reads in the format's own section order.
#[derive(Clone)]
enum Json {
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// Serialize with two-space indentation.
    fn render(&self, out: &mut String, indent: usize) {
        let pad = "  ".repeat(indent);
        let pad_inner = "  ".repeat(indent + 1);
        match self {
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Int(n) => {
                let _ = write!(out, "{n}");
            }
            Json::Str(s) => render_string(s, out),
            Json::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    out.push_str(&pad_inner);
                    item.render(out, indent + 1);
                    out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
                }
                out.push_str(&pad);
                out.push(']');
            }
            Json::Obj(entries) => {
                out.push_str("{\n");
                for (i, (key, value)) in entries.iter().enumerate() {
                    out.push_str(&pad_inner);
                    render_string(key, out);
                    out.push_str(": ");
                    value.render(out, indent + 1);
                    out.push_str(if i + 1 < entries.len() { ",\n" } else { "\n" });
                }
                out.push_str(&pad);
                out.push('}');
            }
        }
    }
}

/// A JSON string literal, escaping what JSON requires.
fn render_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ─── Builder helpers ────────────────────────────────────────────────

/// A string value.
fn s(text: &str) -> Json {
    Json::Str(text.to_string())
}

/// An object from `(key, value)` pairs.
fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// A `$ref` into the schema's `definitions`.
fn reference(name: &str) -> Json {
    obj(vec![("$ref", s(&format!("#/definitions/{name}")))])
}

/// An `anyOf` combinator.
fn any_of(options: Vec<Json>) -> Json {
    obj(vec![("anyOf", Json::Arr(options))])
}

/// A `type` keyword with a description.
fn typed(ty: &str, description: &str) -> Json {
    let mut schema = vec![("type", s(ty))];
    if !description.is_empty() {
        schema.push(("description", s(description)));
    }
    obj(schema)
}

/// The `blank` / `inherit` keywords, as constant schemas.
fn keyword(word: &str, description: &str) -> Json {
    obj(vec![("const", s(word)), ("description", s(description))])
}

/// The unique words of a keyword table, as an `enum` schema —
/// canonical spellings and the aliases the loader also accepts.
fn words_enum<T>(table: &[(&str, T)], description: &str) -> Json {
    let mut words: Vec<&str> = Vec::new();
    for (word, _) in table {
        if !words.contains(word) {
            words.push(word);
        }
    }
    obj(vec![
        ("enum", Json::Arr(words.into_iter().map(s).collect())),
        ("description", s(description)),
    ])
}

/// A schema that also accepts `null` — the field-clearing spelling of
/// the element types' resettable fields.
fn nullable(inner: Json) -> Json {
    any_of(vec![inner, obj(vec![("type", s("null"))])])
}

/// A closed object schema: fixed properties, no others.
fn closed_object(properties: Vec<(&str, Json)>, description: &str) -> Json {
    obj(vec![
        ("type", s("object")),
        ("properties", obj(properties)),
        ("additionalProperties", Json::Bool(false)),
        ("description", s(description)),
    ])
}

// ─── Scalar micro-grammar patterns ──────────────────────────────────

/// The shared description of the length grammar.
const LENGTH_DOC: &str =
    "A length: a bare number (pt), `Npt` absolute, `Nx` parent-relative, or an \
     arithmetic expression over those and the root anchors (`0.5 * text.size`, \
     `text.size / 4`; anchors are `text.size`, `text.lineheight`, `line.width`).";

/// A theme `Length`: number, or a string of digits, unit suffixes,
/// anchors and arithmetic. Permissive — `scalar::parse_length` is the
/// authority.
fn length() -> Json {
    any_of(vec![
        typed("number", LENGTH_DOC),
        obj(vec![
            ("type", s("string")),
            ("pattern", s(r"^\s*[-+*/(). 0-9A-Za-z]+\s*$")),
            ("description", s(LENGTH_DOC)),
        ]),
    ])
}

/// An absolute pt quantity, for the geom fields that carry a plain
/// number rather than a `Length` — the length grammar minus `x` and
/// the anchors.
fn pt() -> Json {
    any_of(vec![
        typed("number", "An absolute size in points."),
        obj(vec![
            ("type", s("string")),
            ("pattern", s(r"^\s*[-+*/(). 0-9pt]+\s*$")),
            ("description", s(
                "An absolute size in points (`11`, `11pt`, or folded arithmetic like `0.5 * 11pt`). \
                 Relative (`x`) and anchored lengths are not meaningful here.",
            )),
        ]),
    ])
}

/// The color grammar: a hex literal, an identifier (palette anchor,
/// named entry or CSS keyword), or a `mix` / `alpha` / `named` /
/// `contrast` call. Permissive about call arguments.
fn color() -> Json {
    obj(vec![
        ("type", s("string")),
        (
            "pattern",
            s(r"^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$|^[A-Za-z][A-Za-z0-9_]*(\(.*\))?$"),
        ),
        (
            "description",
            s("A color: `#rgb` / `#rrggbb` (optionally with alpha), a palette anchor \
               (`paper` / `ink` / `accent`), a named palette entry, a CSS keyword, or a \
               `mix(a, b, t[, space])` / `alpha(color, t)` / `contrast(a, b)` / `named(name)` call."),
        ),
    ])
}

/// A color field's full tri-state: a color, `none` (explicit
/// no-color), or `null` — the last two clear the field where the part
/// lands.
fn color_or_none() -> Json {
    any_of(vec![
        color(),
        keyword("none", "No color — clears the field where this part lands."),
        obj(vec![("type", s("null"))]),
    ])
}

/// One margin side: a length, or `inherit` to leave it unset.
fn margin_side() -> Json {
    any_of(vec![
        length(),
        keyword(
            "inherit",
            "Leave this side unset (inherit from the cascade).",
        ),
    ])
}

/// The margin grammar: a scalar, the CSS 1–4 value list, or a
/// side-keyed map with an `any` default.
fn margin() -> Json {
    any_of(vec![
        length(),
        obj(vec![
            ("type", s("array")),
            ("items", margin_side()),
            ("minItems", Json::Int(1)),
            ("maxItems", Json::Int(4)),
            (
                "description",
                s(
                    "CSS margin shorthand in [top, right, bottom, left] order: one value \
                   for all sides, two for vertical / horizontal, three for top / horizontal / \
                   bottom, four clockwise from the top.",
                ),
            ),
        ]),
        closed_object(
            vec![
                ("top", margin_side()),
                ("right", margin_side()),
                ("bottom", margin_side()),
                ("left", margin_side()),
                ("any", margin_side()),
            ],
            "A margin by side; `any` is the default for sides not named.",
        ),
    ])
}

/// An angle in degrees: a bare number, or `deg` / `rad` / `pi`
/// suffixed.
fn angle() -> Json {
    any_of(vec![
        typed("number", "An angle in degrees."),
        obj(vec![
            ("type", s("string")),
            ("pattern", s(r"^-?(\d+\.?\d*|\.\d+)\s*(deg|rad|pi)?$")),
            (
                "description",
                s("An angle: `45`, `45deg`, `0.5rad`, or `1.5pi` (= 270°)."),
            ),
        ]),
    ])
}

/// A text rotation: `along` / `across`, or a fixed angle.
fn rotation() -> Json {
    any_of(vec![
        words_enum(
            words::ROTATION_WORDS,
            "Rotate with (`along`) or against (`across`) the surface's baseline direction.",
        ),
        angle(),
    ])
}

/// A `FontSpec`: the sparse, per-field-cascading font description.
fn font_spec() -> Json {
    let family = any_of(vec![
        typed(
            "string",
            "A family name, or a comma-separated fallback chain.",
        ),
        obj(vec![
            ("type", s("array")),
            ("items", typed("string", "A family name or generic keyword.")),
            (
                "description",
                s("A fallback chain of family names and generic keywords (serif, sans-serif, mono, …)."),
            ),
        ]),
    ]);
    let weight = any_of(vec![
        obj(vec![
            ("type", s("integer")),
            ("minimum", Json::Int(1)),
            ("maximum", Json::Int(1000)),
            ("description", s("A numeric weight, 1–1000.")),
        ]),
        words_enum(words::FONT_WEIGHT_WORDS, "A CSS weight name."),
    ]);
    let width = any_of(vec![
        typed("number", "A CSS font-stretch percentage."),
        words_enum(words::FONT_WIDTH_WORDS, "A width name."),
    ]);
    let style = any_of(vec![
        obj(vec![
            ("enum", Json::Arr(vec![s("normal"), s("italic"), s("oblique")])),
            (
                "description",
                s("`oblique` alone slants by the default angle; use { oblique: <angle> } to set it."),
            ),
        ]),
        closed_object(
            vec![("oblique", angle())],
            "An oblique style with an explicit slant angle.",
        ),
    ]);
    closed_object(
        vec![
            ("family", nullable(family)),
            ("weight", nullable(weight)),
            ("width", nullable(width)),
            ("style", nullable(style)),
            (
                "features",
                obj(vec![
                    ("type", s("object")),
                    (
                        "additionalProperties",
                        typed("boolean", "Feature on or off."),
                    ),
                    (
                        "description",
                        s("OpenType feature tags (`tnum`, `smcp`, …), merged per tag."),
                    ),
                ]),
            ),
            (
                "variations",
                obj(vec![
                    ("type", s("object")),
                    ("additionalProperties", typed("number", "The axis value.")),
                    (
                        "description",
                        s("Variable-font axis settings (`opsz`, …), merged per tag."),
                    ),
                ]),
            ),
        ],
        "A font description; every field cascades independently and `null` clears one.",
    )
}

/// A dash pattern: a named pattern, or an inline step list.
fn linetype() -> Json {
    any_of(vec![
        words_enum(words::LINETYPE_WORDS, "A named dash pattern."),
        obj(vec![
            ("type", s("array")),
            (
                "items",
                any_of(vec![
                    length(),
                    obj(vec![
                        ("type", s("object")),
                        (
                            "properties",
                            obj(vec![
                                ("dash", length()),
                                ("gap", length()),
                                ("dot", length()),
                                ("marker", typed("string", "A named marker.")),
                            ]),
                        ),
                        ("additionalProperties", Json::Bool(false)),
                        ("minProperties", Json::Int(1)),
                        ("maxProperties", Json::Int(1)),
                    ]),
                ]),
            ),
            (
                "description",
                s(
                    "An inline step list: plain lengths alternating dash / gap, or \
                   `{ dash: … }` / `{ gap: … }` / `{ dot: … }` / `{ marker: name }` step maps.",
                ),
            ),
        ]),
    ])
}

// ─── Filter grammar ─────────────────────────────────────────────────

/// A `filter` field: the call-form scalar, a named-key primitive, a
/// graph sequence, or the `{ nodes: […], out: name }` spelling.
fn filter() -> Json {
    reference("filterValue")
}

/// An `in:` / `in2:` value: `source-graphic`, `source-alpha`,
/// `previous`, or the name of an earlier node.
fn filter_input() -> Json {
    typed(
        "string",
        "What the node reads: `source-graphic`, `source-alpha`, `previous`, or the `as:` \
         name of an earlier node.",
    )
}

/// A fixed-length list of numbers.
fn number_list(len: i64, description: &str) -> Json {
    obj(vec![
        ("type", s("array")),
        ("items", typed("number", "")),
        ("minItems", Json::Int(len)),
        ("maxItems", Json::Int(len)),
        ("description", s(description)),
    ])
}

/// The `light` of a lighting primitive.
fn light_source() -> Json {
    any_of(vec![
        closed_object(
            vec![("distant", number_list(2, "[azimuth, elevation]"))],
            "A distant light (the default, at [45, 45]).",
        ),
        closed_object(
            vec![("point", number_list(3, "[x, y, z]"))],
            "A point light.",
        ),
        obj(vec![
            ("type", s("object")),
            (
                "properties",
                obj(vec![(
                    "spot",
                    obj(vec![
                        ("type", s("object")),
                        (
                            "properties",
                            obj(vec![
                                ("x", typed("number", "")),
                                ("y", typed("number", "")),
                                ("z", typed("number", "")),
                                ("points_at", number_list(3, "[x, y, z]")),
                                ("specular_exponent", typed("number", "")),
                                ("limiting_cone_angle", typed("number", "")),
                            ]),
                        ),
                        ("required", Json::Arr(vec![s("x"), s("y"), s("z")])),
                        ("additionalProperties", Json::Bool(false)),
                    ]),
                )]),
            ),
            ("additionalProperties", Json::Bool(false)),
            ("description", s("A spot light.")),
        ]),
    ])
}

/// One `component-transfer` channel: `identity`, a table list, or a
/// `linear` / `gamma` function.
fn transfer_function() -> Json {
    any_of(vec![
        keyword("identity", "The identity transfer."),
        obj(vec![
            ("type", s("array")),
            ("items", typed("number", "")),
            ("description", s("A table of interpolation values.")),
        ]),
        closed_object(
            vec![("linear", number_list(2, "[slope, intercept]"))],
            "A linear transfer.",
        ),
        closed_object(
            vec![("gamma", number_list(3, "[amplitude, exponent, offset]"))],
            "A gamma transfer.",
        ),
    ])
}

/// The shadow parameter shape `shadow` / `drop-shadow` /
/// `drop-shadow-only` share: named keys, or the four-item list.
fn shadow_params() -> Json {
    any_of(vec![
        obj(vec![
            ("type", s("object")),
            (
                "properties",
                obj(vec![
                    ("dx", reference("length")),
                    ("dy", reference("length")),
                    ("std_dev", reference("length")),
                    ("color", reference("color")),
                ]),
            ),
            ("required", Json::Arr(vec![s("std_dev")])),
            ("additionalProperties", Json::Bool(false)),
            (
                "description",
                s("The shadow's offset, blur and color (`ink` by default)."),
            ),
        ]),
        obj(vec![
            ("type", s("array")),
            (
                "items",
                any_of(vec![reference("length"), reference("color")]),
            ),
            ("minItems", Json::Int(4)),
            ("maxItems", Json::Int(4)),
            ("description", s("[dx, dy, std_dev, color].")),
        ]),
    ])
}

/// Every named filter primitive, as `(key, parameter schema)` pairs —
/// the dispatch set of `filter::parse_named_primitive`.
fn filter_primitives() -> Vec<(&'static str, Json)> {
    let length = || reference("length");
    let color = || reference("color");
    let number = || typed("number", "");
    let channel = || words_enum(words::CHANNEL_WORDS, "A channel selector.");
    // The CSS color functions: one bare number (a fraction, degrees
    // for hue-rotate).
    let color_functions = [
        "brightness",
        "contrast",
        "grayscale",
        "hue-rotate",
        "invert",
        "opacity",
        "saturate",
        "sepia",
    ];
    let mut primitives: Vec<(&'static str, Json)> =
        vec![
            ("blur", length()),
            ("shadow", shadow_params()),
            ("drop-shadow", shadow_params()),
            ("drop-shadow-only", shadow_params()),
            (
                "glow",
                obj(vec![
                    ("type", s("object")),
                    (
                        "properties",
                        obj(vec![("std_dev", length()), ("color", color())]),
                    ),
                    ("required", Json::Arr(vec![s("std_dev")])),
                    ("additionalProperties", Json::Bool(false)),
                    (
                        "description",
                        s("A zero-offset shadow-only glow (`ink` by default)."),
                    ),
                ]),
            ),
            (
                "inner-glow",
                obj(vec![
                    ("type", s("object")),
                    (
                        "properties",
                        obj(vec![
                            ("width", length()),
                            ("std_dev", length()),
                            ("color", color()),
                        ]),
                    ),
                    ("required", Json::Arr(vec![s("width"), s("std_dev")])),
                    ("additionalProperties", Json::Bool(false)),
                    ("description", s("An inner glow (`ink` by default).")),
                ]),
            ),
            (
                "offset",
                closed_object(
                    vec![("dx", length()), ("dy", length())],
                    "An offset (both 0 by default).",
                ),
            ),
            ("flood", color()),
            (
                "color-matrix",
                number_list(20, "The 4×5 matrix, row-major."),
            ),
            (
                "component-transfer",
                closed_object(
                    vec![
                        ("r", transfer_function()),
                        ("g", transfer_function()),
                        ("b", transfer_function()),
                        ("a", transfer_function()),
                    ],
                    "Per-channel transfer functions.",
                ),
            ),
            (
                "convolve-matrix",
                obj(vec![
                    ("type", s("object")),
                    (
                        "properties",
                        obj(vec![
                            (
                                "order",
                                number_list(2, "[columns, rows] (`[3, 3]` by default)."),
                            ),
                            (
                                "kernel",
                                obj(vec![
                                    ("type", s("array")),
                                    ("items", number()),
                                    (
                                        "description",
                                        s("The convolution kernel; its length must match `order`."),
                                    ),
                                ]),
                            ),
                            ("divisor", number()),
                            ("bias", number()),
                        ]),
                    ),
                    ("required", Json::Arr(vec![s("kernel")])),
                    ("additionalProperties", Json::Bool(false)),
                ]),
            ),
            (
                "morphology",
                obj(vec![
                    ("type", s("object")),
                    (
                        "properties",
                        obj(vec![
                            ("operator", words_enum(words::MORPHOLOGY_WORDS, "")),
                            ("radius", length()),
                        ]),
                    ),
                    ("required", Json::Arr(vec![s("operator"), s("radius")])),
                    ("additionalProperties", Json::Bool(false)),
                ]),
            ),
            (
                "turbulence",
                closed_object(
                    vec![
                        ("kind", words_enum(words::TURBULENCE_WORDS, "")),
                        ("base_frequency", number_list(2, "[x, y]")),
                        ("num_octaves", typed("integer", "")),
                        ("seed", number()),
                    ],
                    "Fractal noise / turbulence.",
                ),
            ),
            (
                "displacement-map",
                closed_object(
                    vec![
                        ("in2", filter_input()),
                        ("scale", number()),
                        ("x-channel", channel()),
                        ("y-channel", channel()),
                    ],
                    "Displace by a channel of `in2`.",
                ),
            ),
            (
                "tile",
                Json::Bool(true), // the value is ignored
            ),
            ("image", typed("string", "An image href.")),
            (
                "blend",
                obj(vec![
                    ("type", s("object")),
                    (
                        "properties",
                        obj(vec![
                            (
                                "mode",
                                words_enum(words::BLEND_KEYWORD_WORDS, "A CSS blend mode."),
                            ),
                            ("in2", filter_input()),
                        ]),
                    ),
                    ("required", Json::Arr(vec![s("mode")])),
                    ("additionalProperties", Json::Bool(false)),
                ]),
            ),
            (
                "composite",
                obj(vec![
                    ("type", s("object")),
                    (
                        "properties",
                        obj(vec![
                            (
                                "operator",
                                obj(vec![
                                    (
                                        "enum",
                                        Json::Arr(
                                            words::COMPOSITE_WORDS
                                                .iter()
                                                .map(|(w, _)| s(w))
                                                .chain([s("arithmetic")])
                                                .collect(),
                                        ),
                                    ),
                                    (
                                        "description",
                                        s("`arithmetic` takes its coefficients in `k`."),
                                    ),
                                ]),
                            ),
                            ("k", number_list(4, "[k1, k2, k3, k4], for `arithmetic`.")),
                            ("in2", filter_input()),
                        ]),
                    ),
                    ("required", Json::Arr(vec![s("operator")])),
                    ("additionalProperties", Json::Bool(false)),
                ]),
            ),
            (
                "diffuse-lighting",
                closed_object(
                    vec![
                        ("surface_scale", number()),
                        ("diffuse_constant", number()),
                        ("light", light_source()),
                    ],
                    "Diffuse lighting.",
                ),
            ),
            (
                "specular-lighting",
                closed_object(
                    vec![
                        ("surface_scale", number()),
                        ("specular_constant", number()),
                        ("specular_exponent", number()),
                        ("light", light_source()),
                    ],
                    "Specular lighting.",
                ),
            ),
            (
                "unknown",
                obj(vec![
                ("type", s("object")),
                (
                    "properties",
                    obj(vec![
                        ("tag", typed("integer", "The primitive's tag.")),
                        (
                            "payload",
                            obj(vec![
                                ("type", s("array")),
                                (
                                    "items",
                                    obj(vec![
                                        ("type", s("integer")),
                                        ("minimum", Json::Int(0)),
                                        ("maximum", Json::Int(255)),
                                    ]),
                                ),
                            ]),
                        ),
                    ]),
                ),
                ("required", Json::Arr(vec![s("tag")])),
                ("additionalProperties", Json::Bool(false)),
                (
                    "description",
                    s("The forward-compat slot: a primitive this build does not know, carried \
                       raw. Never written by hand."),
                ),
            ]),
            ),
        ];
    for function in color_functions {
        primitives.push((
            function,
            typed(
                "number",
                "A fraction (degrees for `hue-rotate`, with no unit suffix).",
            ),
        ));
    }
    primitives
}

/// The full filter value grammar (see [`filter`]).
fn filter_value() -> Json {
    // The call-form scalar: one of the callable names, parenthesized
    // arguments. Argument details are the loader's business.
    let call = obj(vec![
        ("type", s("string")),
        (
            "pattern",
            s(
                r"^(blur|shadow|drop-shadow|drop-shadow-only|glow|inner-glow|brightness|contrast|grayscale|greyscale|hue-rotate|invert|opacity|saturate|sepia)\(.*\)\s*$",
            ),
        ),
        (
            "description",
            s(
                "A filter call: `blur(4pt)`, `shadow(6pt, 10pt, 8pt, ink)`, `glow(4pt, ink)`, \
               `inner-glow(2pt, 4pt, accent)`, or a CSS color function like `brightness(1.2)` \
               (`greyscale` is accepted for `grayscale`).",
            ),
        ),
    ]);
    let primitives = filter_primitives();
    // The named-key single form: exactly one primitive key, nothing
    // else in the map.
    let single: Vec<Json> = primitives
        .iter()
        .map(|(key, params)| {
            obj(vec![
                ("type", s("object")),
                ("properties", obj(vec![(key, params.clone())])),
                ("required", Json::Arr(vec![s(key)])),
                ("additionalProperties", Json::Bool(false)),
            ])
        })
        .collect();
    // A graph node: one primitive key plus the `in:` / `as:` wiring.
    let node_variants: Vec<Json> = primitives
        .iter()
        .map(|(key, params)| {
            obj(vec![
                ("type", s("object")),
                (
                    "properties",
                    obj(vec![
                        (key, params.clone()),
                        ("in", filter_input()),
                        (
                            "as",
                            typed("string", "The name later nodes reference this output by."),
                        ),
                    ]),
                ),
                ("required", Json::Arr(vec![s(key)])),
                ("additionalProperties", Json::Bool(false)),
            ])
        })
        .collect();
    let node_list = || {
        obj(vec![
            ("type", s("array")),
            ("items", any_of(node_variants.clone())),
            ("minItems", Json::Int(1)),
        ])
    };
    any_of(vec![
        call,
        any_of(single),
        obj(vec![
            ("type", s("array")),
            ("items", any_of(node_variants.clone())),
            ("minItems", Json::Int(1)),
            (
                "description",
                s(
                    "A filter graph: each node reads the previous node's output unless `in:` \
                   says otherwise; the last node is the output.",
                ),
            ),
        ]),
        obj(vec![
            ("type", s("object")),
            (
                "properties",
                obj(vec![
                    ("nodes", node_list()),
                    (
                        "out",
                        typed(
                            "string",
                            "The `as:` name of the node that is the filter's output.",
                        ),
                    ),
                ]),
            ),
            ("required", Json::Arr(vec![s("nodes")])),
            ("additionalProperties", Json::Bool(false)),
            (
                "description",
                s("A filter graph whose output is a named node."),
            ),
        ]),
    ])
}

// ─── Element types and slots ────────────────────────────────────────

/// The sparse `TextElement` fields.
fn text_element() -> Json {
    closed_object(
        vec![
            ("font", nullable(reference("fontSpec"))),
            ("color", color_or_none()),
            ("size", nullable(length())),
            (
                "align",
                nullable(words_enum(words::HALIGN_WORDS, "Horizontal alignment.")),
            ),
            (
                "valign",
                nullable(words_enum(words::VALIGN_WORDS, "Vertical alignment.")),
            ),
            ("angle", nullable(rotation())),
            ("lineheight", nullable(length())),
            ("tracking", nullable(length())),
            (
                "underline",
                nullable(typed("boolean", "Underline the text.")),
            ),
            (
                "strikethrough",
                nullable(typed("boolean", "Strike through the text.")),
            ),
            ("margin", nullable(margin())),
            ("text_stroke", color_or_none()),
            ("text_linewidth", nullable(length())),
            (
                "markdown",
                nullable(typed(
                    "boolean",
                    "Style the text as rich (markdown-flavoured) text.",
                )),
            ),
            ("filter", nullable(filter())),
        ],
        "A text element; omitted fields inherit, `null` clears a field the base sets.",
    )
}

/// The sparse `LineElement` fields.
fn line_element() -> Json {
    closed_object(
        vec![
            ("color", color_or_none()),
            ("width", nullable(length())),
            ("linetype", nullable(linetype())),
            (
                "style",
                nullable(words_enum(
                    words::LINE_STYLE_WORDS,
                    "Single or double stroke.",
                )),
            ),
            ("cap", nullable(words_enum(words::CAP_WORDS, "Stroke cap."))),
            (
                "join",
                nullable(words_enum(words::JOIN_WORDS, "Stroke join.")),
            ),
            ("filter", nullable(filter())),
        ],
        "A line element; omitted fields inherit, `null` clears a field the base sets.",
    )
}

/// The per-side border shorthand a rect element's `color` / `width` /
/// `style` also accept: a 1–4 entry list in `[top, right, bottom,
/// left]` order.
fn per_side_shorthand(entry: Json) -> Json {
    obj(vec![
        ("type", s("array")),
        ("items", entry),
        ("minItems", Json::Int(1)),
        ("maxItems", Json::Int(4)),
        (
            "description",
            s("A per-side shorthand, expanded in [top, right, bottom, left] order."),
        ),
    ])
}

/// The sparse `RectElement` fields, including the per-side `sides`
/// border overrides.
fn rect_element() -> Json {
    let side = any_of(vec![
        keyword("blank", "Suppress the border on this side."),
        closed_object(
            vec![
                ("width", length()),
                ("color", color()),
                ("linetype", linetype()),
                (
                    "style",
                    words_enum(words::LINE_STYLE_WORDS, "Single or double stroke."),
                ),
            ],
            "One side's border override.",
        ),
    ]);
    let sides = closed_object(
        vec![
            ("top", side.clone()),
            ("right", side.clone()),
            ("bottom", side.clone()),
            ("left", side.clone()),
            (
                "width",
                any_of(vec![length(), per_side_shorthand(length())]),
            ),
            ("color", any_of(vec![color(), per_side_shorthand(color())])),
            (
                "linetype",
                any_of(vec![linetype(), per_side_shorthand(linetype())]),
            ),
            (
                "style",
                any_of(vec![
                    words_enum(words::LINE_STYLE_WORDS, "Single or double stroke."),
                    per_side_shorthand(words_enum(words::LINE_STYLE_WORDS, "")),
                ]),
            ),
        ],
        "Per-side border overrides; a side absent here falls back to the element's own \
         color / width / linetype / style.",
    );
    closed_object(
        vec![
            ("fill", color_or_none()),
            (
                "color",
                any_of(vec![color_or_none(), per_side_shorthand(color())]),
            ),
            (
                "width",
                any_of(vec![nullable(length()), per_side_shorthand(length())]),
            ),
            ("linetype", nullable(linetype())),
            (
                "style",
                any_of(vec![
                    nullable(words_enum(
                        words::LINE_STYLE_WORDS,
                        "Single or double stroke.",
                    )),
                    per_side_shorthand(words_enum(words::LINE_STYLE_WORDS, "")),
                ]),
            ),
            ("corner_radius", nullable(length())),
            ("sides", sides),
            ("filter", nullable(filter())),
        ],
        "A rect element; omitted fields inherit, `null` clears a field the base sets.",
    )
}

/// An element slot: `blank` hides the element, `inherit` is the
/// no-opinion spelling, a map states fields.
fn slot(element: &str, description: &str) -> Json {
    obj(vec![
        (
            "anyOf",
            Json::Arr(vec![
                keyword("blank", "Hide this element entirely."),
                keyword("inherit", "No opinion — the cascade decides."),
                reference(element),
            ]),
        ),
        ("description", s(description)),
    ])
}

// ─── Cascade containers ─────────────────────────────────────────────

/// The `AxisTheme` field keys, shared by every layer of the `PerAxis`
/// cascade and by the legend's axis.
fn axis_fields(extra: Vec<(&str, Json)>) -> Json {
    let mut properties = vec![
        ("title", slot("textElement", "The axis title.")),
        ("text", slot("textElement", "The tick labels.")),
        ("line", slot("lineElement", "The axis line.")),
        ("ticks", slot("lineElement", "The major ticks.")),
        ("ticks_minor", slot("lineElement", "The minor ticks.")),
        ("tick_length", length()),
        ("tick_length_minor", length()),
        ("tick_gap", length()),
        ("title_gap", length()),
        (
            "title_location",
            words_enum(
                words::TITLE_LOCATION_WORDS,
                "Where the title sits relative to the labels.",
            ),
        ),
        (
            "label_location",
            words_enum(
                words::TITLE_LOCATION_WORDS,
                "Where the labels sit relative to the plot.",
            ),
        ),
    ];
    properties.extend(extra);
    obj(vec![
        ("type", s("object")),
        ("properties", obj(properties)),
        ("additionalProperties", Json::Bool(false)),
    ])
}

/// An axis value: `blank` hides its element slots, a map states fields.
fn axis_value() -> Json {
    any_of(vec![
        keyword("blank", "Hide this axis's elements."),
        axis_fields(Vec::new()),
    ])
}

/// An axis channel layer: field keys plus side-keyed nesting. A
/// channel with a single rail (Ternary's `z`) takes no side keys.
fn axis_channel(sides: &[&str]) -> Json {
    let mut fields = vec![(
        "blank",
        typed("boolean", "Blank this channel's unstated leaf slots."),
    )];
    for side in sides {
        fields.push((*side, axis_value()));
    }
    axis_fields(fields)
}

/// The `PerAxis` cascade under `plot.axis`.
fn per_axis() -> Json {
    let channel_x = axis_channel(&["bottom", "top"]);
    let channel_y = axis_channel(&["left", "right"]);
    any_of(vec![
        keyword(
            "blank",
            "Hide every axis element, except slots the document states.",
        ),
        closed_object(
            vec![
                ("blank", typed("boolean", "Blank every unstated axis slot.")),
                ("all", axis_value()),
                ("x", channel_x.clone()),
                ("theta", channel_x),
                ("y", channel_y.clone()),
                ("radius", channel_y),
                ("z", axis_channel(&[])),
            ],
            "The axis cascade: `all`, then per channel (`x` / `y` / `z`, the first two \
             aliased `theta` / `radius` in polar contexts), then per side. `x` and \
             `theta` — likewise `y` and `radius` — are aliases; use one. `z` serves \
             three-channel projections (Ternary) and takes no side keys.",
        ),
    ])
}

/// A `PerChannel` container over line slots — the panel grids.
fn per_channel_line() -> Json {
    let channel = slot("lineElement", "One channel's grid lines.");
    closed_object(
        vec![
            ("blank", typed("boolean", "Blank the unstated channels.")),
            ("all", slot("lineElement", "Every channel's grid lines.")),
            ("x", channel.clone()),
            ("theta", channel.clone()),
            ("y", channel.clone()),
            ("radius", channel.clone()),
            ("z", channel),
        ],
        "A per-channel container: `all`, `x` / `y` / `z` (the first two aliased \
         `theta` / `radius`). `z` serves three-channel projections (Ternary).",
    )
}

/// A `Sided` container — strips — over one slot type.
fn sided(element: &str, description: &str) -> Json {
    let side_slot = || slot(element, "One side's element.");
    let channel = |sides: [&str; 2]| {
        closed_object(
            vec![(sides[0], side_slot()), (sides[1], side_slot())],
            "One channel's per-side slots.",
        )
    };
    any_of(vec![
        keyword("blank", "Blank the container's unstated leaf slots."),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank the container's unstated leaf slots."),
                ),
                ("all", side_slot()),
                ("x", channel(["bottom", "top"])),
                ("theta", channel(["bottom", "top"])),
                ("y", channel(["left", "right"])),
                ("radius", channel(["left", "right"])),
                ("bottom", side_slot()),
                ("top", side_slot()),
                ("left", side_slot()),
                ("right", side_slot()),
            ],
            description,
        ),
    ])
}

// ─── Plot section ───────────────────────────────────────────────────

/// The `LegendTheme` field keys, shared by `plot.legend` and the
/// named variants.
fn legend_fields(extra: Vec<(&str, Json)>, description: &str) -> Json {
    let key = any_of(vec![
        keyword("blank", "Hide the key frames."),
        closed_object(
            vec![
                ("frame", slot("rectElement", "The key frame.")),
                ("width", length()),
                ("height", length()),
                ("spacing", length()),
            ],
            "The legend keys.",
        ),
    ]);
    let bar = any_of(vec![
        keyword("blank", "Hide the color-bar frame."),
        closed_object(
            vec![
                ("length", length()),
                ("width", length()),
                ("frame", slot("rectElement", "The bar frame.")),
            ],
            "The color bar.",
        ),
    ]);
    let mut properties = vec![
        (
            "blank",
            typed("boolean", "Blank the legend's unstated element slots."),
        ),
        ("background", slot("rectElement", "The legend background.")),
        ("title", slot("textElement", "The legend title.")),
        (
            "text",
            slot("textElement", "The key labels (sugar for `axis.text`)."),
        ),
        ("margin", margin()),
        ("padding", margin()),
        (
            "direction",
            words_enum(
                words::DIRECTION_WORDS,
                "Which way keys / the bar flow; `auto` derives it from the placement side.",
            ),
        ),
        ("axis", axis_value()),
        ("key", key),
        ("bar", bar),
    ];
    properties.extend(extra);
    obj(vec![
        ("type", s("object")),
        ("properties", obj(properties)),
        ("additionalProperties", Json::Bool(false)),
        ("description", s(description)),
    ])
}

/// The `plot.geom` map: per-archetype default styles, every field
/// tri-state.
fn geom() -> Json {
    closed_object(
        vec![
            (
                "point",
                closed_object(
                    vec![
                        ("size", pt()),
                        ("shape", nullable(typed("string", "A named point shape."))),
                        ("fill", color_or_none()),
                        ("stroke", color_or_none()),
                        ("stroke_width", pt()),
                        ("marker_outline", pt()),
                    ],
                    "Point mark defaults.",
                ),
            ),
            (
                "line",
                closed_object(
                    vec![
                        ("stroke", color_or_none()),
                        ("width", pt()),
                        ("cap", words_enum(words::CAP_WORDS, "Stroke cap.")),
                        ("join", words_enum(words::JOIN_WORDS, "Stroke join.")),
                    ],
                    "Line mark defaults.",
                ),
            ),
            (
                "polygon",
                closed_object(
                    vec![
                        ("fill", color_or_none()),
                        ("stroke", color_or_none()),
                        ("width", pt()),
                        ("cap", words_enum(words::CAP_WORDS, "Stroke cap.")),
                        ("join", words_enum(words::JOIN_WORDS, "Stroke join.")),
                    ],
                    "Polygon mark defaults.",
                ),
            ),
            (
                "text",
                closed_object(
                    vec![
                        ("size", pt()),
                        ("font", nullable(reference("fontSpec"))),
                        ("fill", color_or_none()),
                        ("anchor_x", typed("number", "Horizontal text anchor, 0–1.")),
                        ("anchor_y", typed("number", "Vertical text anchor, 0–1.")),
                        ("bg_fill", color_or_none()),
                        ("bg_stroke", color_or_none()),
                        ("bg_linewidth", pt()),
                        ("tracking", typed("number", "Letter tracking, in pt.")),
                        ("underline", typed("boolean", "Underline the text.")),
                        (
                            "strikethrough",
                            typed("boolean", "Strike through the text."),
                        ),
                        ("text_stroke", color_or_none()),
                        ("text_linewidth", pt()),
                        (
                            "markdown",
                            typed("boolean", "Style mark text as rich text."),
                        ),
                    ],
                    "Text mark defaults.",
                ),
            ),
        ],
        "Default styles for the four mark archetypes.",
    )
}

/// The `plot` section: panel chrome, axes, legends, strips and geom
/// defaults.
fn plot() -> Json {
    let panel = any_of(vec![
        keyword("blank", "Hide the panel background, border and grids."),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank the panel's unstated slots."),
                ),
                ("background", slot("rectElement", "The panel background.")),
                ("border", slot("rectElement", "The panel border.")),
                (
                    "grid",
                    any_of(vec![
                        keyword("blank", "Hide both grid levels' unstated channels."),
                        closed_object(
                            vec![("major", per_channel_line()), ("minor", per_channel_line())],
                            "The major and minor grid levels.",
                        ),
                    ]),
                ),
            ],
            "The panel group: background, border and the two grid levels.",
        ),
    ]);
    let legend = any_of(vec![
        keyword("blank", "Hide the legend's element slots."),
        legend_fields(
            vec![("spacing", length()), ("gap", length())],
            "The plot's own legend; `spacing` and `gap` are plot-level and not \
             available on variants.",
        ),
    ]);
    let strip = any_of(vec![
        keyword("blank", "Hide the strip backgrounds and text."),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank the strips' unstated slots."),
                ),
                ("background", sided("rectElement", "The strip backgrounds.")),
                ("text", sided("textElement", "The strip labels.")),
                ("padding", margin()),
            ],
            "The facet strips.",
        ),
    ]);
    any_of(vec![
        keyword(
            "blank",
            "Hide the plot chrome, except slots the document states.",
        ),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank every unstated plot-chrome slot."),
                ),
                ("panel", panel),
                ("axis", per_axis()),
                ("legend", legend),
                (
                    "legend_variants",
                    obj(vec![
                        ("type", s("object")),
                        (
                            "additionalProperties",
                            any_of(vec![
                                keyword("none", "Remove the variant where this part lands."),
                                legend_fields(Vec::new(), "A named legend variant."),
                            ]),
                        ),
                        (
                            "description",
                            s(
                                "Named legend variants; each merges over the variant of the same \
                               name, or over the base legend.",
                            ),
                        ),
                    ]),
                ),
                ("strip", strip),
                ("geom", geom()),
            ],
            "The plot chrome: panel, axes, legends, strips and geom defaults.",
        ),
    ])
}

// ─── Table section ──────────────────────────────────────────────────

/// A `TableCellThemePart`: `blank` hides text and background; a map
/// states `text` / `background` slots and `padding`.
fn table_cell() -> Json {
    any_of(vec![
        keyword("blank", "Hide this layer's cell text and background."),
        closed_object(
            vec![
                ("blank", typed("boolean", "Blank this layer's cell slots.")),
                ("text", slot("textElement", "The cell text.")),
                ("background", slot("rectElement", "The cell background.")),
                ("padding", nullable(margin())),
            ],
            "A cell theme; `padding: null` clears padding the base sets.",
        ),
    ])
}

/// The heading-block cascade: `{ all, spanner, column_label,
/// stub_head }`.
fn table_heading() -> Json {
    any_of(vec![
        keyword(
            "blank",
            "Hide the heading cells, except layers the document states.",
        ),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank the heading's unstated leaf slots."),
                ),
                ("all", table_cell()),
                ("spanner", table_cell()),
                ("column_label", table_cell()),
                ("stub_head", table_cell()),
            ],
            "The heading cascade: `all`, then the spanner / column-label / stub-head leaves.",
        ),
    ])
}

/// An `Alternating` cell container — `{ all, odd, even }` — for zebra
/// striping.
fn table_alternating(description: &str) -> Json {
    any_of(vec![
        keyword("blank", "Hide the unstated parity layers."),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank the unstated parity layers."),
                ),
                ("all", table_cell()),
                ("odd", table_cell()),
                ("even", table_cell()),
            ],
            description,
        ),
    ])
}

/// One rule region: `horizontal` / `vertical` interior rules and the
/// per-side `frame`.
fn table_region_rules() -> Json {
    any_of(vec![
        keyword("blank", "Hide this region's rules."),
        closed_object(
            vec![
                ("blank", typed("boolean", "Blank this region's rule slots.")),
                (
                    "horizontal",
                    slot("lineElement", "Rules at interior horizontal edges."),
                ),
                (
                    "vertical",
                    slot("lineElement", "Rules at interior vertical edges."),
                ),
                (
                    "frame",
                    slot(
                        "rectElement",
                        "The region's outer boundary, claimed per side.",
                    ),
                ),
            ],
            "One region's rules; regions inherit through a fixed cascade — `stub` → \
             `body`, `summary` → `body`, `grand_summary` → `summary`, everything → `all`.",
        ),
    ])
}

/// The `table.rules` map: one region-rules block per region.
fn table_rules() -> Json {
    let region = || table_region_rules();
    any_of(vec![
        keyword(
            "blank",
            "Hide every rule, except slots the document states.",
        ),
        closed_object(
            vec![
                ("blank", typed("boolean", "Blank every unstated rule slot.")),
                ("all", region()),
                ("header", region()),
                ("labels", region()),
                ("stub", region()),
                ("body", region()),
                ("summary", region()),
                ("grand_summary", region()),
                ("footer", region()),
                ("row_group", region()),
            ],
            "The rule regions.",
        ),
    ])
}

/// The `table` section: cell themes by region, rule regions, padding
/// and alignment.
fn table() -> Json {
    let text_slot = |what: &str| slot("textElement", what);
    any_of(vec![
        keyword(
            "blank",
            "Hide the table chrome, cells and rules, except stated slots.",
        ),
        closed_object(
            vec![
                (
                    "blank",
                    typed("boolean", "Blank every unstated table slot."),
                ),
                ("title", text_slot("The table title.")),
                ("subtitle", text_slot("The table subtitle.")),
                ("caption", text_slot("The table caption.")),
                ("footnote", text_slot("The table footnote.")),
                ("heading", table_heading()),
                (
                    "body",
                    table_alternating("The body cells, zebra-striped by row parity."),
                ),
                (
                    "columns",
                    table_alternating("Column-parity layers under the body's row parity."),
                ),
                ("stub", table_cell()),
                ("row_group", table_cell()),
                ("summary", table_cell()),
                ("grand_summary", table_cell()),
                ("rules", table_rules()),
                ("cell_padding", margin()),
                ("title_padding", margin()),
                ("subtitle_padding", margin()),
                ("caption_padding", margin()),
                ("footnote_padding", margin()),
                (
                    "halign",
                    words_enum(words::HALIGN_WORDS, "Cell text alignment."),
                ),
                (
                    "valign",
                    words_enum(words::VALIGN_WORDS, "Cell text vertical alignment."),
                ),
                ("spanner_gap", length()),
            ],
            "The table theme: cell themes by region, rule regions, padding and alignment.",
        ),
    ])
}

// ─── Rich text section ──────────────────────────────────────────────

/// The rich-text length vocabulary: `Npt` absolute, `Nx` of the
/// parent's value, `Nem` of the run's own size, `Nrem` of the run's
/// base size — with the same constant-folding arithmetic as theme
/// lengths. Permissive; `scalar::parse_length_spec` is the authority.
fn length_spec() -> Json {
    any_of(vec![
        typed(
            "number",
            "An absolute length in points (rich-text lengths also take `x`, `em` and `rem` \
             suffixes and arithmetic — spell those as strings).",
        ),
        obj(vec![
            ("type", s("string")),
            ("pattern", s(r"^\s*[-+*/(). 0-9A-Za-z]+\s*$")),
            (
                "description",
                s(
                    "A rich length: `11pt`, `0.85x` (of the parent's value), `1em` (of the \
                   run's own size), `1rem` (of the base size), or arithmetic over those.",
                ),
            ),
        ]),
    ])
}

/// A rich line-height: a bare multiplier, or an absolute / relative
/// length.
fn lineheight_spec() -> Json {
    any_of(vec![
        typed("number", "A line-height multiplier."),
        obj(vec![
            ("type", s("string")),
            ("pattern", s(r"^\s*[-+*/(). 0-9A-Za-z]+\s*$")),
            (
                "description",
                s("A line-height: a bare multiplier (`1.2`), `Npt` absolute, or `Nx` of the parent."),
            ),
        ]),
    ])
}

/// The rich margin / padding / border-width shorthand: the CSS 1–4
/// value rule over rich lengths. Wholesale per entry — a partial
/// shorthand fills its omitted sides with zero.
/// One side of a rich shorthand: a rich length, or `inherit` to fill
/// the side from the base entry (zero when it sets nothing).
fn rich_side() -> Json {
    any_of(vec![
        length_spec(),
        keyword(
            "inherit",
            "Fill this side from the base entry (zero when it sets nothing).",
        ),
    ])
}

fn rich_sides() -> Json {
    any_of(vec![
        length_spec(),
        obj(vec![
            ("type", s("array")),
            ("items", rich_side()),
            ("minItems", Json::Int(1)),
            ("maxItems", Json::Int(4)),
            (
                "description",
                s(
                    "CSS shorthand in [top, right, bottom, left] order. Wholesale per entry: \
                   omitted sides read as zero, not from the base sheet.",
                ),
            ),
        ]),
        closed_object(
            vec![
                ("top", rich_side()),
                ("right", rich_side()),
                ("bottom", rich_side()),
                ("left", rich_side()),
                ("any", rich_side()),
            ],
            "Per-side rich lengths; `any` is the default for sides not named, and sides \
             not set anywhere read as zero.",
        ),
    ])
}

/// A rich color field: a color, or `null` for an explicit no-color
/// (rich-text fields have no `none` reset spelling).
fn rich_color() -> Json {
    any_of(vec![color(), obj(vec![("type", s("null"))])])
}

/// A `StyleDelta` — the per-selector style map. Every field overlays
/// the base entry's; omission inherits.
fn style_delta() -> Json {
    closed_object(
        vec![
            ("family", typed("string", "A font family name.")),
            (
                "weight",
                any_of(vec![
                    obj(vec![
                        ("type", s("integer")),
                        ("minimum", Json::Int(1)),
                        ("maximum", Json::Int(1000)),
                        ("description", s("A numeric weight, 1–1000.")),
                    ]),
                    words_enum(words::FONT_WEIGHT_WORDS, "A CSS weight name."),
                ]),
            ),
            ("italic", typed("boolean", "Italic glyphs.")),
            ("width", typed("number", "The font-width ratio.")),
            ("size", length_spec()),
            ("color", rich_color()),
            (
                "tracking",
                typed("number", "Letter tracking, in thousandths of an em."),
            ),
            ("underline", typed("boolean", "Underline the run.")),
            ("strikethrough", typed("boolean", "Strike through the run.")),
            ("baseline", length_spec()),
            ("text_stroke", rich_color()),
            ("text_stroke_width", length_spec()),
            (
                "features",
                obj(vec![
                    ("type", s("object")),
                    (
                        "propertyNames",
                        obj(vec![
                            ("pattern", s(r"^.{4}$")),
                            ("description", s("An OpenType tag — exactly 4 characters.")),
                        ]),
                    ),
                    (
                        "additionalProperties",
                        any_of(vec![
                            typed("boolean", "Feature on or off."),
                            obj(vec![
                                ("type", s("integer")),
                                ("minimum", Json::Int(0)),
                                ("description", s("An explicit feature value.")),
                            ]),
                        ]),
                    ),
                    (
                        "description",
                        s("OpenType feature settings, per 4-character tag."),
                    ),
                ]),
            ),
            ("lineheight", lineheight_spec()),
            (
                "align",
                words_enum(words::HALIGN_WORDS, "Paragraph alignment."),
            ),
            (
                "text_direction",
                words_enum(words::TEXT_DIRECTION_WORDS, "Paragraph direction."),
            ),
            ("indent", length_spec()),
            ("hanging", length_spec()),
            ("margin", rich_sides()),
            ("padding", rich_sides()),
            ("background", rich_color()),
            ("border_color", color_or_none()),
            ("border_width", rich_sides()),
            ("border_radius", length_spec()),
            ("border_type", linetype()),
            ("filter", filter()),
            (
                "bullet",
                obj(vec![
                    ("type", s("array")),
                    ("items", typed("string", "A marker string.")),
                    (
                        "description",
                        s(
                            "List markers by nesting depth, cycling; `[]` suppresses the \
                           bullet at every depth.",
                        ),
                    ),
                ]),
            ),
            (
                "skip_inherit",
                obj(vec![
                    ("type", s("array")),
                    (
                        "items",
                        words_enum(words::STYLE_FIELD_WORDS, "A style field name."),
                    ),
                    (
                        "description",
                        s("Fields that read the grandparent entry instead of the parent."),
                    ),
                ]),
            ),
        ],
        "A selector's style delta; every field overlays the base entry's, and omission inherits.",
    )
}

/// The `rich_text` section: a base-sheet choice plus the selector →
/// `StyleDelta` map. The reserved markdown selectors are enumerated
/// for autocomplete; custom `.class` and `#id` keys are accepted
/// (quote `#id` — unquoted, `#` starts a YAML comment).
fn rich_text() -> Json {
    let entry = || {
        any_of(vec![
            keyword("none", "Remove this selector where the part lands."),
            reference("styleDelta"),
        ])
    };
    // The reserved selectors, from the same default-sheet table the
    // loader's near-miss check reads. The sheet's map is unordered —
    // sort so the emitted schema is stable.
    let sheet = crate::rich::RichTextStyleSheet::new();
    let mut names: Vec<&str> = sheet.iter().map(|(name, _)| name).collect();
    names.sort_unstable();
    let reserved: Vec<(String, Json)> = names
        .into_iter()
        .map(|name| (name.to_string(), entry()))
        .collect();
    closed_object(
        vec![
            (
                "base",
                words_enum(
                    words::SHEET_BASE_WORDS,
                    "What the sheet builds on: the sheet in place (`inherit`), the built-in \
                     sheet (`default`), or nothing (`empty`).",
                ),
            ),
            (
                "selectors",
                obj(vec![
                    ("type", s("object")),
                    ("properties", Json::Obj(reserved)),
                    ("additionalProperties", entry()),
                    (
                        "description",
                        s(
                            "Selector name → style delta. Entries overlay the base sheet per \
                           field; `none` removes one. Custom `.class` and `#id` keys are kept \
                           verbatim — quote `\"#id\"` keys.",
                        ),
                    ),
                ]),
            ),
        ],
        "The rich (markdown-flavoured) text style sheet.",
    )
}

// ─── Scales section ─────────────────────────────────────────────────

/// One scale kind's `discrete` / `continuous` default sequences.
/// Tri-state per sequence: absent keeps the base, `null` clears to
/// no-opinion, a list replaces wholesale.
fn scale_kind(entry: Json, description: &str) -> Json {
    let sequence = |what: &str| {
        obj(vec![
            (
                "anyOf",
                Json::Arr(vec![
                    obj(vec![
                        ("type", s("array")),
                        ("items", entry.clone()),
                        ("description", s(what)),
                    ]),
                    obj(vec![("type", s("null"))]),
                ]),
            ),
            (
                "description",
                s(
                    "Absent keeps the base sequence, `null` clears it to no-opinion, a list \
                   replaces it wholesale.",
                ),
            ),
        ])
    };
    closed_object(
        vec![
            ("discrete", sequence("The sequence indexed by category.")),
            (
                "continuous",
                sequence("The sequence interpolated across the range."),
            ),
        ],
        description,
    )
}

/// The `scales` section: default value sequences per scale kind, per
/// scale type.
fn scales() -> Json {
    closed_object(
        vec![
            (
                "color",
                scale_kind(
                    color(),
                    "Color sequences; entries take the full color grammar.",
                ),
            ),
            (
                "shape",
                scale_kind(
                    typed("string", "A shape-registry name."),
                    "Shape sequences, by registry name.",
                ),
            ),
            (
                "linetype",
                scale_kind(linetype(), "Linetype sequences: words or step lists."),
            ),
            (
                "alpha",
                scale_kind(
                    obj(vec![
                        ("type", s("number")),
                        ("minimum", Json::Int(0)),
                        ("maximum", Json::Int(1)),
                        ("description", s("An alpha value, 0–1.")),
                    ]),
                    "Alpha sequences.",
                ),
            ),
            (
                "size",
                scale_kind(
                    reference("length"),
                    "Size sequences; anchored entries (`0.2 * text.size`) re-level with the \
                     theme's root sizes.",
                ),
            ),
            (
                "linewidth",
                scale_kind(
                    reference("length"),
                    "Linewidth sequences; anchored entries (`0.5 * line.width`) follow the \
                     root line.",
                ),
            ),
        ],
        "Default value sequences a scale falls back to when the plot supplies none.",
    )
}

// ─── The root document ──────────────────────────────────────────────

/// The `palette` section: anchors individually, `named` per entry.
fn palette() -> Json {
    closed_object(
        vec![
            ("paper", color()),
            ("ink", color()),
            ("accent", color()),
            (
                "named",
                obj(vec![
                    ("type", s("object")),
                    ("additionalProperties", color_or_none()),
                    (
                        "description",
                        s(
                            "The named-color map; entries merge per entry over the base, and \
                           `none` removes one where the part lands. Names are letters, digits \
                           and `_`.",
                        ),
                    ),
                ]),
            ),
        ],
        "The palette override: anchors individually, named entries per entry.",
    )
}

/// The generated draft-07 JSON Schema for theme documents, as JSON
/// text. Covers the whole format: the root document, `palette`, the
/// element types and cascade containers, and the `plot`, `table`,
/// `rich_text` and `scales` subtrees.
pub fn theme_schema_json() -> String {
    let mut out = String::new();
    theme_schema().render(&mut out, 0);
    out.push('\n');
    out
}

/// The schema document as a [`Json`] tree.
fn theme_schema() -> Json {
    obj(vec![
        ("$schema", s("http://json-schema.org/draft-07/schema#")),
        (
            "$id",
            s("https://raw.githubusercontent.com/posit-dev/agalma/main/schema/theme-yaml.schema.json"),
        ),
        ("title", s("agalma theme")),
        (
            "description",
            s("A hand-authorable theme or theme part for the agalma theme format \
               (`docs/theme-yaml.md`). Every key is optional: omission means no opinion, \
               `blank` hides an element slot or subtree, and `field: null` clears a field \
               the base sets."),
        ),
        ("type", s("object")),
        (
            "properties",
            obj(vec![
                (
                    "api_version",
                    obj(vec![
                        ("type", s("string")),
                        ("pattern", s(r"^theme/1(\.0)?$")),
                        (
                            "description",
                            s("The format version; this build reads `theme/1.0`."),
                        ),
                    ]),
                ),
                (
                    "extends",
                    typed(
                        "string",
                        "The base this document merges over: a built-in variant (`default`, \
                         `dark`, `minimal`, `classic`, `bw`, `void`), a host-registry \
                         `@name`, or a path to another theme file.",
                    ),
                ),
                (
                    "complete",
                    typed(
                        "boolean",
                        "`complete: true` seals the document as a full theme over its base \
                         (the null theme when there is no `extends`).",
                    ),
                ),
                ("name", typed("string", "The document's display name (inert metadata).")),
                ("description", typed("string", "A free-text description (inert metadata).")),
                (
                    "version",
                    any_of(vec![
                        typed("string", "A version tag (inert metadata)."),
                        typed("number", "A version tag (inert metadata)."),
                    ]),
                ),
                ("palette", palette()),
                ("text", text_element()),
                ("line", line_element()),
                ("rect", rect_element()),
                ("title", slot("textElement", "The plot title.")),
                ("subtitle", slot("textElement", "The plot subtitle.")),
                ("caption", slot("textElement", "The plot caption.")),
                (
                    "text_align_to",
                    words_enum(
                        words::ALIGN_TO_WORDS,
                        "Whether titles align to the panel column or the figure edge.",
                    ),
                ),
                ("background", slot("rectElement", "The figure background.")),
                ("margin", margin()),
                ("padding", margin()),
                ("locale", typed("string", "A BCP 47 locale tag for number formatting.")),
                ("scales", scales()),
                ("rich_text", rich_text()),
                ("plot", plot()),
                ("table", table()),
            ]),
        ),
        ("additionalProperties", Json::Bool(false)),
        (
            "definitions",
            obj(vec![
                ("length", length()),
                ("pt", pt()),
                ("color", color()),
                ("colorOrNone", color_or_none()),
                ("margin", margin()),
                ("angle", angle()),
                ("rotation", rotation()),
                ("fontSpec", font_spec()),
                ("linetype", linetype()),
                ("filterValue", filter_value()),
                ("lengthSpec", length_spec()),
                ("styleDelta", style_delta()),
                ("textElement", text_element()),
                ("lineElement", line_element()),
                ("rectElement", rect_element()),
            ]),
        ),
    ])
}
