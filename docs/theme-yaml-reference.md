# Theme YAML reference

The complete user-facing documentation for the agalma theme YAML
format: how to write, extend, and share a theme file.

The loader and exporter live in this crate behind the `yaml` feature
(`load_theme` / `load_theme_part` / `ThemeLoader` / `ThemeRegistry` /
`export_theme` / `export_theme_diff` / `export_theme_part`),
re-exported by hephaestus as `hephaestus::plot::theme::*` behind its
`theme-yaml` feature. Everything below is about the files themselves;
no Rust knowledge is needed to author one.

For the design rationale behind the format, see
[theme-yaml.md](theme-yaml.md).

## Contents

- [A first theme](#a-first-theme)
- [Document anatomy](#document-anatomy)
- [Themes and parts](#themes-and-parts)
- [Inheritance and the cascade](#inheritance-and-the-cascade)
- [Scalar grammars](#scalar-grammars)
- [Top-level reference](#top-level-reference)
- [The `plot` section](#the-plot-section)
- [The `table` section](#the-table-section)
- [The `rich_text` section](#the-rich_text-section)
- [Cascade containers](#cascade-containers)
- [Built-in variants](#built-in-variants)
- [Sharing themes](#sharing-themes)
- [Editor integration](#editor-integration)
- [Troubleshooting](#troubleshooting)
- [Format versioning](#format-versioning)

## A first theme

```yaml
api_version: theme/1.0
name: Brand theme
extends: minimal

palette:
  accent: "#d55e00"
  named:
    brand: "#e53e3e"

text:
  font: { family: "Source Sans 3" }
  size: 10pt

title:
  font: { weight: bold }
  size: 1.4x

plot:
  panel:
    grid:
      major:
        x: blank              # hide the vertical major grid lines
  axis:
    x:
      bottom: { title: blank }
```

Every document is **sparse**: it states only what it cares about, and
everything else comes from the base it extends (or from the
application it lands in). You never restate inherited values.

## Document anatomy

A theme file is a single YAML mapping. Its top-level keys, in the
order the exporter writes them:

| key | role |
| --- | --- |
| `api_version` | format version the file is written against (`theme/1.0`) |
| `name` / `description` / `version` | inert document metadata |
| `extends` | base theme or part to build on |
| `complete` | seal the document against built-in drift |
| `palette` | color anchors and named colors |
| `text` / `line` / `rect` | the three root elements |
| `title` / `subtitle` / `caption` | figure-level text elements |
| `text_align_to` | what titles align against (`panel` or `edge`) |
| `background` | the figure background (a rect element) |
| `margin` / `padding` | figure margin and padding |
| `locale` | locale tag string, passed through unparsed |
| `rich_text` | the markdown style sheet |
| `plot` | everything plot-scoped: panel, axes, legends, strips, geom defaults |
| `table` | everything table-scoped: cell themes, rules, paddings |

Unknown keys are load **errors**, with a "did you mean …" suggestion
when one is close. This is deliberate: it is what catches typos.

### `api_version`

```yaml
api_version: theme/1.0
```

Optional to write, enforced when present. The loader checks it before
anything else and rejects a different major version, a newer minor
version, or a malformed value with
`unsupported api_version "…" — this build reads "theme/1.0"`. The
exporter always emits it. See [Format versioning](#format-versioning).

### Document metadata

```yaml
name: Corporate dark
description: Brand theme for slide decks
version: 1.2
```

Three inert keys, never consulted during loading. They exist so a
theme picker can show a display name; `ThemeRegistry` indexes a folder
of theme files by their `name:`. Nothing resolves against them —
`extends` looks at registered names, not at what a file calls itself.

## Themes and parts

Every file parses into the same sparse structure. What loading
*returns* depends on the file's own keys, because a file is useful in
two ways:

- A **complete theme** stands alone: it has a base to merge over, so
  every question a renderer can ask has an answer.
- A **theme part** is a sparse override meant to be merged onto a
  theme by the caller — a tweak, not a fork. The motivating shape is
  "remove the vertical grid lines on this one plot."

The kind rules, precisely:

| document declares | loads as |
| --- | --- |
| `complete: true` | theme — merged over the null theme |
| `complete: true`, `extends` a theme | theme — merged over it |
| `extends` a built-in variant or a theme file | theme — merged over it |
| `extends` a part file | part — composed part-over-part |
| none of the above (optionally `complete: false`) | part |

`complete: true` against a *part* base is a load error (there is no
theme to seal), as is `complete: false` against a *theme* base (the
document is complete by construction — drop the key).

The loader projects one way each: `load_theme` returns a theme and
errors on a part document; `load_theme_part` returns a part and errors
on a theme document — each message points at the other loader.

A theme document is validated as a whole after merging: every named
color reference must resolve against the merged palette, and the
palette must hold no reference cycle. A part skips that validation —
a name it doesn't define may be defined where it lands; unknown at
draw time, a name resolves to ink.

### `extends`

```yaml
extends: minimal              # a built-in variant
extends: "@corporate"         # a theme from the host registry
extends: base-theme.yaml      # another file, relative to this one
```

- **A built-in variant name** (`default`, `dark`, `minimal`,
  `classic`, `bw`, `void`) is always a theme.
- **A `"@name"`** refers to a document in the host's registry (see
  [Sharing themes](#sharing-themes)). The `@` sigil keeps the host
  namespace apart from built-ins and paths. Registered documents may
  themselves extend built-ins, paths, or other `@name`s; cycles are a
  load error, and the kind of the registered document propagates per
  the table above.
- **A path** is resolved relative to the extending file, recursively.
  Cycles are a load error.

### `complete: true`

By default, any value a file leaves unset is taken from
`Theme::default()` — so the file's rendering can drift if the built-in
default ever changes. A document that wants no such coupling declares:

```yaml
complete: true
```

The file then merges over the **null theme** instead: every slot
inheriting, margins and paddings zeroed, a grayscale palette (white
paper, black ink, neutral gray accent, no named colors). What an
unmentioned numeric field reads is then a fixed **format constant** at
draw time (point size 5pt, line width 1pt, legend key size 1.2 × the
root text lineheight, …) — never a built-in variant's current
settings. The rendered output depends only on the file and those
constants, so the theme is sealed against drift.

Two consequences:

- **A minimal complete file is valid.** Roots plus a palette is a
  real theme; what you don't say, the constants say.
- **The constants are fixed, not styled.** A complete file that wants
  the default theme's look must say so itself. Exporting the default
  theme (`export_theme`) produces exactly such a file — it is the
  practical starting point for a hand-tuned complete theme, and is
  checked in as `tests/fixtures/theme_default.yaml`.

## Inheritance and the cascade

### Three states for every element slot

Everything visual in a theme is an **element** — a text run, a line,
or a rectangle — sitting in a named **slot** (`axis.text`,
`panel.border`, `legend.background`, …). Every slot has exactly three
states:

| YAML | meaning |
| --- | --- |
| key absent | inherit — no opinion, falls through to the parent |
| `slot: inherit` | inherit, spelled out — resets the slot against a base that sets it |
| `slot: blank` | hidden — never falls through, draws nothing |
| `slot: { …map… }` | set — per-field merge over the parent |

Omission and `inherit` are the same state; the word exists because a
file is always merged over a base, and omission keeps the *base's*
slot. To undo a base's `blank` or set value without pinning your own,
spell `inherit`.

Elements cascade most-specific-first: an axis-title color set on
`axis.x.bottom.title` beats one on `axis.all.title`, which beats one
on the root `text` element, which beats the format's concrete
fallbacks.

### Resetting a single field: `field: null`

Inside a set map, every field has the analogous tri-state:

| YAML | effect |
| --- | --- |
| key absent | no opinion — the base's field cascades through |
| `field: null` | **reset** — clear the field, dropping the base's value |
| `field: <value>` | set — override the base's field |

A reset field resolves onward exactly as an unset one does — through
the parent elements to the format constants. `title: { size: null }`
reads "the title has no size opinion of its own," which is different
from the base's pinned size, and is *not* a hidden title. On color
fields the reset has a dedicated word: `fill: none` ("transparent /
not rendered"); `null` is accepted as a synonym so the rule "null
clears" is uniform.

Resets apply everywhere a field is optional: element fields, the
typed axis fields (`tick_length`, …), table cell `padding`, geom
default colors, and the geom / legend numeric fields. Three spots
merge rather than replace and so take no reset: a rect element's
per-side border arrays, a font's `features` / `variations` lists, and
rich-text selector fields. Elsewhere `null` is an **error** — on
slots, margins, and plain scalars, omission already says "unset."

### Blanking whole subtrees

Any subtree that contains element slots may itself be set to `blank`,
which expands to `blank` on every slot inside it, recursively:

```yaml
plot:
  axis: blank                  # every axis, every channel, both sides
```

Deeper settings win over the blank above them, so exemptions are
just… settings:

```yaml
plot:
  axis:
    blank: true                        # every axis…
    x:
      bottom: { title: { size: 1x } }  # …except the bottom title
```

Inside a container map, `blank: true` is the same sugar in a form
that allows sibling keys.

### Palette merging is additive

The palette merges granularly, so a file that extends `minimal` and
adds one brand color does not wipe the base's named ramp:

- `paper` / `ink` / `accent` merge individually.
- `named` merges per entry — new names are added, an existing name
  replaces just that definition.
- Override entries resolve against the **merged** palette:
  `panel: mix(paper, ink, 0.15)` reads the child's merged anchors, and
  entries referencing `panel` pick up the new level.
- A **self-reference reads the definition in place where the file
  lands**: `panel: mix(panel, ink, 0.15)` darkens the *inherited*
  `panel`, whatever theme that turns out to be. A theme document that
  self-references a name with no inherited definition is a load error;
  mutual references between entries are cycles and are load errors.
- `named: { panel: none }` removes an entry where the file lands. In
  a *theme* document a removal whose name is still referenced is a
  load error; in a part it is fine, and references resolve to ink at
  draw time.

### Naming conventions

Keys are snake_case, enum values are lowercase words. Unit suffixes
live in the values, not the keys — the field is `size`, the value
`11pt` or `1.2x`. Where a flat family of related fields shares a real
noun prefix, the format groups them under it (`plot.panel.grid.major`,
`plot.legend.spacing`).

## Scalar grammars

Every scalar has a verbose map equivalent; the scalars exist so the
common cases are one line.

### Length

| YAML | meaning |
| --- | --- |
| `11`, `11pt` | 11 points, absolute |
| `1.2x` | 1.2 × the parent's value of the same field |
| `0.5 * text.size` | anchored to a root value (below) |
| `{ abs: 11 }`, `{ rel: 1.2 }` | explicit fallback forms |

Bare numbers are **points**, not multipliers — relatives must say so
with `x` ("times the parent").

Simple arithmetic is allowed and constant-folds at parse time:
`0.5 * 11pt`, `2 * 5.5pt`, `(4pt + 1pt) / 2`. This is for hand
editing, not a variable system.

#### Root anchors

Three dotted identifiers stand for the resolved values of the theme's
root elements:

| atom | value |
| --- | --- |
| `text.size` | the root text element's resolved size |
| `text.lineheight` | the root text element's resolved lineheight |
| `line.width` | the root line element's resolved width |

```yaml
title:
  margin: [0, 0, 0.5 * text.size, 0]     # the half-line idiom
axis:
  all:
    tick_length: 2.5 * line.width
    tick_gap: text.size / 4
```

An anchored length is **symbolic**: it resolves at draw time against
the effective theme's roots, so a child theme that overrides
`text.size` re-anchors every referenced length (the property CSS `rem`
has). Anchors scale and divide only: `text.size * 2` and
`text.size / 4` are valid; adding an anchor to a plain length,
multiplying two anchors, dividing *by* an anchor, or combining one
with `x` are load errors. An anchor referenced inside its own root
element (`text: { size: 1.2 * text.size }`) reads the concrete
default, so an anchor never depends on itself.

### Color

One string grammar covering every color:

| YAML | meaning |
| --- | --- |
| `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa` | a fixed color |
| `paper`, `ink`, `accent` | the palette anchors |
| any other bare identifier | a palette `named` entry, then a CSS color keyword |
| `named(panel)` | a palette entry, explicitly |
| `mix(a, b, 0.4)` | 40% of the way from `a` to `b`, in sRGB |
| `mix(a, b, 0.4, oklab)` | the same, interpolated in Oklab |
| `alpha(ink, 0.5)` | a color with its alpha scaled |
| `none` | "no color" — the reset spelling on color fields (`null` is a synonym) |

A bare identifier resolves in this order: palette anchor → entry of
the effective palette's `named` map → CSS color keyword
(`dodgerblue`, `forestgreen`, …) → load error. Palette entries win a
name collision with a CSS keyword; `named(x)` is the explicit spelling
for readability. One caveat: a *typo'd* palette name that happens to
be a CSS keyword resolves to that keyword rather than erroring.

The structural keywords `blank`, `inherit` and `none` are never color
names: they are load errors in color position, and `palette.named` may
not define them (nor `null`). Color names otherwise consist of
letters, digits and `_`. Function arguments are themselves color
expressions, so names work bare everywhere: `mix(panel, ink, 0.15)`.

> **YAML gotcha:** inside a `{ … }` flow map, quote color expressions
> — YAML ends a plain scalar at `, `. Write
> `{ fill: "mix(panel, paper, 0.5)" }`. Block-style entries on their
> own line need no quoting.

### Margin

CSS shorthand over length entries, in `[top, right, bottom, left]`
order:

```yaml
margin: 5pt                     # all sides
margin: [5pt, 10pt]             # [vertical, horizontal]
margin: [0, 10pt, 5pt]          # [top, horizontal, bottom]
margin: [0, 10pt, 5pt, 10pt]    # all four
margin: { top: 5pt, left: 0 }   # omitted sides inherit
margin: { any: 5pt, bottom: 11pt }
margin: [0, 0, inherit, 0]      # per-side explicit inherit
margin: [0, 0, 0.5x, 0]         # entries may be relative
```

### Font

```yaml
font:
  family: "Inter"            # or a comma-separated string, split on commas
  weight: 600                # 1..=1000, or a name: thin … regular, bold, black
  width: 87.5                # percentage, or a name: condensed, expanded, …
  style: italic              # normal | italic | oblique, or { oblique: 10deg }
  features: { tnum: true, smcp: false }    # OpenType feature tags
  variations: { opsz: 14 }                 # variable-font axes
```

Each field cascades independently; `features` / `variations` merge per
tag. Weight names: `thin`, `extra_light`, `light`, `regular`, `medium`,
`semibold`, `bold`, `extra_bold`, `black` (common aliases like
`normal`, `semi-bold`, `heavy` accepted). Width names:
`ultra_condensed` … `ultra_expanded` (hyphenated spellings accepted).
Generic families — `serif`, `sans-serif`, `monospace`, `cursive`,
`fantasy`, `system-ui` — are matched case-insensitively and act as
fallback entries. A bare `oblique` stands for 14°.

### Linetype

`linetype` accepts a named pattern — `solid`, `dashed`, `dotted`,
`dashdot` — or an inline step list:

```yaml
linetype: [4pt, 2pt]                          # plain dashes
linetype: [{ dash: 4pt }, { dot: 1pt }]       # dash-dot by steps
```

### Angle

Text rotation is `along` or `across` (the renderer supplies the
surface's baseline: horizontal / vertical on straight axis sides, the
arc tangent on polar baselines), or a fixed angle as a bare number of
degrees or a suffixed string: `45`, `45deg`, `0.5rad`, `1.5pi`
(= 270°). The font style's `{ oblique: … }` takes the same spellings.

### Enums

| key | values |
| --- | --- |
| `align` | `start`, `center`, `end`, `justify` |
| `valign` | `top`, `middle`, `baseline`, `bottom` |
| `style` (line/rect) | `single`, `double` |
| `cap` | `butt`, `round`, `square` |
| `join` | `miter`, `round`, `bevel` |
| `text_align_to` | `panel`, `edge` |
| `title_location`, `label_location` | `outside`, `inside` |
| `direction` (legend) | `auto`, `horizontal`, `vertical` |
| `fit` (image) | `stretch`, `cover`, `contain` |
| `sampling` (image) | `nearest`, `bilinear` |

`text_align_to: panel` aligns titles to the panel column; `edge`
aligns them to the figure edge (the full plot interior).

## Top-level reference

### `palette`

```yaml
palette:
  paper: "#ffffff"
  ink: "#1a1a1a"
  accent: "#3373d9"
  named:
    grid: mix(paper, ink, 0.08)
    panel: mix(paper, ink, 0.04)
    brand: "#e53e3e"
```

`paper` is the surface color, `ink` the foreground, `accent` the
highlight; `named` holds everything else. Merging is additive — see
[Palette merging is additive](#palette-merging-is-additive).

### The root elements: `text`, `line`, `rect`

The roots sit at the bottom of every cascade: any element field left
unset anywhere in the theme resolves to the root of its kind.

**Text element** fields:

| field | grammar | notes |
| --- | --- | --- |
| `color` | color | |
| `size` | length | usually `11pt` on the root, `1.2x` below it |
| `font` | font map | cascades per field |
| `align` / `valign` | enum | |
| `angle` | angle | |
| `lineheight` | bare multiplier or `Npt` | |
| `tracking` | bare number | 1/1000 em |
| `underline` / `strikethrough` | bool | |
| `margin` | margin | |
| `text_stroke` | color | outline color around glyphs |
| `text_linewidth` | length | outline width |
| `markdown` | bool | parse the run as rich (markdown) text |

**Line element** fields: `color`, `width`, `linetype`, `style`,
`cap`, `join`.

**Rect element** fields: the line fields plus `fill` and
`corner_radius`, and per-side border overrides under `sides` — see
below.

### `title`, `subtitle`, `caption`

Text elements for the figure's headings and footnote, cascading to the
root `text`. Typically:

```yaml
title:
  font: { weight: bold }
  size: 1.2x
  align: start
  margin: [0, 0, 5.5pt]
```

### `text_align_to`, `background`, `margin`, `padding`, `locale`

```yaml
text_align_to: panel      # what title align/valign reference: panel | edge
background:               # the figure background — a rect element
  fill: paper
margin: 0                 # outside the figure
padding: 5.5pt            # between background border and content
locale: de-DE             # passed through unparsed
```

### `scales`

Default value sequences for scales — what a scale falls back to when
the plot supplies no explicit values. Each scale kind splits by scale
type, and every sequence is optional; a missing sequence means "no
opinion" and the consumer uses its own ramps.

```yaml
scales:
  color:
    discrete: [accent, panel, "mix(paper, ink, 0.4)"]   # indexed by category
    continuous: ["#440154", "#21918c", "#fde725"]       # interpolated across the range
  shape:
    discrete: [circle, square, triangle]                # shape-registry names
  linetype:
    discrete: [solid, dashed, [6, 2, 1, 2]]             # words or step lists
  alpha:
    discrete: [0.4, 1]                                  # values in 0..=1
  size:
    discrete: [1pt, 0.2 * text.size, 0.5 * text.size]   # lengths, anchorable
  linewidth:
    continuous: [0.5 * line.width, 2 * line.width]      # follows the root line
```

- All six kinds — `color`, `shape`, `linetype`, `alpha`, `size`,
  `linewidth` — carry `discrete` and `continuous` fields; the split
  is uniform even where one side has no mainstream analogue, so
  consumers are free to give it meaning.
- Color sequences take the full [color grammar](#color), including
  palette anchors and named entries. Quote entries whose spelling
  contains a comma (`mix` / `alpha` calls) inside a flow list.
- Linetype entries are anything the [linetype grammar](#linetype)
  reads: a word, an inline step list, or a block step sequence.
- Size and linewidth entries are [lengths](#length) and stay
  symbolic: an entry anchored to a root element (`0.2 * text.size`,
  `0.5 * line.width`) re-levels when the theme's root sizes change —
  one base-size change moves the whole ramp while keeping its
  relative spread. The consumer resolves each entry at draw time and,
  for a continuous sequence, interpolates the resolved pt values.
- Sequences merge **wholesale**: a child file's `discrete` list
  replaces the base's, it does not concatenate or merge per entry.
  `discrete: null` clears the sequence back to no-opinion.

## The `plot` section

```yaml
plot:
  panel: { … }
  axis: { … }
  legend: { … }
  legend_variants: { … }
  strip: { … }
  geom: { … }
```

### `plot.panel`

```yaml
panel:
  background:            # rect element — the panel fill and frame
    fill: panel
  border: blank          # rect element — an additional frame over the background
  grid:
    major:
      all: { color: grid, width: 0.5pt }
      x: blank           # hide vertical majors only
    minor:
      all: { color: grid, width: 0.25pt }
```

The grid channels are a `PerChannel` container: `all`, `x`, `y`, `z` (with
?`theta` / `radius` accepted as aliases for polar plots). Blanking `x`
really does leave the `y` channel and the shared `all` hairline alone.

#### Per-side borders: `sides`

A rect element's four borders can be overridden per side under
`sides` (named to stay out of the way of border element *slots* like
`panel.border`):

```yaml
border:
  color: ink
  width: 1pt
  sides:
    bottom: { width: 2pt, style: double }
    left: blank              # no border on the left
```

Each of `width`, `color`, `linetype` and `style` inside `sides` also
takes a margin-style shorthand list in `[top, right, bottom, left]`
order:

```yaml
border:
  sides:
    width: [0, 1pt]          # top/bottom 0, left/right 1pt
```

The shorthand list also works one level up, directly on the element's
`color`, `width` and `style` — `border: { color: [blue, red] }` is
`sides: { color: [blue, red] }` spelled shorter. `linetype` is the
exception at that level: a sequence there is already an inline dash
pattern. A side absent from `sides` falls back to the scalar fields.

### `plot.axis`

A `PerAxis` cascade of axis partials — `all`, `x`, `y`, and per-side
`x.bottom` and friends — each holding any of:

| field | kind | notes |
| --- | --- | --- |
| `title` | text element slot | |
| `text` | text element slot | tick labels |
| `line` | line element slot | the axis line itself |
| `ticks` / `ticks_minor` | line element slots | |
| `tick_length` / `tick_length_minor` | length | negative points inward |
| `tick_gap` | length | tick end → label |
| `title_gap` | length | label rail → title |
| `title_location` / `label_location` | `outside` / `inside` | |

```yaml
axis:
  all:
    ticks: { width: 2pt }        # every axis, both projections
    text: { size: 0.85x }
  x:
    title: { margin: [1x, 0, 0, 0] }
    bottom:
      title: blank               # just the bottom axis title
```

### `plot.legend`

```yaml
legend:
  background: blank        # rect element
  margin: 0
  padding: 6pt
  direction: auto          # key flow: auto | horizontal | vertical
  title: { font: { weight: 600 } }   # text element
  text: { size: 0.9x }               # key labels — a text element
  axis:                  # the shared axis surface the legend reuses
    line: blank
    ticks: blank
  key:                   # the swatch cell for discrete keys
    frame: { fill: panel }
    width: 1.2 * text.lineheight
    height: 1.2 * text.lineheight
    spacing: 4pt
  bar:                   # the colorbar for continuous scales
    length: 100pt
    width: 1.2 * text.lineheight
    frame: {}
  spacing: 10pt          # between keys / bars within one legend
  gap: 10pt              # between multiple legends
```

`direction: auto` derives the flow from the placement side —
horizontal for top / bottom legends, vertical for left / right and
in-panel ones; a concrete value overrides that.

`legend.text` is the spelling for the legend's key labels, which
internally share the axis theme's text slot; `legend.axis` remains
available for the rest of the shared axis surface.

### `plot.legend_variants`

A name → legend-theme map of named legend variants. Each entry merges
over `plot.legend` per field, so a variant states only its
differences. Setting a variant to `none` removes one the base
registers.

### `plot.strip`

Facet strips, in a `Sided` container:

```yaml
strip:
  background:
    all: { fill: strip }
  text:
    all: { color: strip_text, size: 0.8x }
    x:
      bottom: { font: { weight: bold } }
  padding: 5.5pt
```

`background` and `text` are element slots keyed `{ all, x: { top,
bottom }, y: { left, right } }`. Side keys may also appear directly
under `all` for the common "every bottom strip" case.

### `plot.geom`

Drawing defaults for the four mark archetypes — `point`, `line`,
`polygon`, `text`. The theme does not know the consumer's geom
inventory: a consumer maps each of its drawing primitives onto one
archetype (a stroke-only spline reads `line`; a filled ribbon reads
`polygon`) and keeps any finer-grained defaults of its own outside the
theme. The numeric fields' unset state is a fixed format constant
rather than an inheritance, so `field: null` resets them to that
constant.

```yaml
geom:
  point:
    size: 5pt                # format constant: 5pt
    shape: circle
    fill: ink
    stroke: none
    stroke_width: 1pt
    marker_outline: 0.5pt    # outline width for stamped point markers
  line:    { stroke: ink, width: 1pt, cap: butt, join: miter }
  polygon: { fill: ink, stroke: none, width: 1pt, cap: butt, join: miter }
  text:
    size: 12pt
    font:                    # same shape as a text element's font
      family: [sans-serif]
      weight: regular
      width: normal          # ultra-condensed … ultra-expanded
      style: normal          # normal | italic | { oblique: <deg> }
      features: { liga: true, tnum: false }
      variations: { opsz: 14 }
    fill: ink
    anchor_x: 0.5            # 0 = left, 1 = right
    anchor_y: 0.5            # 0 = bottom, 1 = top
    bg_fill: none            # label box behind the text
    bg_stroke: none
    bg_linewidth: 1pt
    tracking: 0
    underline: false
    strikethrough: false
    text_stroke: none
    text_linewidth: 1pt
    markdown: false
```

## The `table` section

A table theme styles cells by region and draws rules (borders)
between them.

```yaml
table:
  footnote: { … }        # text element
  heading: { … }         # cell themes: all, spanner, column_label, stub_head
  body: { … }            # alternating: all / odd / even
  columns: { … }         # alternating: all / odd / even
  stub: { … }            # cell theme
  row_group: { … }       # cell theme
  summary: { … }         # cell theme
  grand_summary: { … }   # cell theme
  rules: { … }           # rule regions
  cell_padding: [6pt, 3.75pt]
  title_padding: [3pt, 3.75pt]
  subtitle_padding: [3pt, 3.75pt]
  caption_padding: [3pt, 3.75pt]
  footnote_padding: [3pt, 3.75pt]
  halign: start
  valign: top
  spanner_gap: 6pt
```

A **cell theme** holds a `text` element slot, a `background` rect
element slot, and a `padding` margin. `body` and `columns` are
`Alternating` containers — `{ all, odd, even }`, each a sparse layer —
for zebra striping:

```yaml
body:
  all:
    text: { size: 0.8x, align: start }
    background: { fill: panel }
  even:
    background: { fill: mix(panel, ink, 0.03) }
```

One `stub_head` covers both plain row labels and group stubs; row
groups are styled through the separate `row_group` cell theme and rule
region.

### `table.rules`

Each rule region carries three slots:

- `horizontal` and `vertical` — line elements drawn at **interior**
  edges between two cells of the region; `width` is the rule
  thickness.
- `frame` — a rect element whose per-side borders claim the region's
  outer boundary.

The regions are `all`, `header`, `labels`, `stub`, `body`, `summary`,
`grand_summary`, `footer`, `row_group`. They inherit through a fixed
cascade — `stub` → `body`, `summary` → `body`,
`grand_summary` → `summary`, everything → `all` — so a width set on
`body.horizontal` would appear between summary rows too unless the
summary region pins its own. (This is why the default theme carries an
explicit `horizontal: { width: 0 }` on the summary regions: an
explicit set, not an omission, so the body's hairline can't cascade
through.)

```yaml
rules:
  body:
    frame:
      sides:
        bottom: { width: 1.5pt, color: ink }
  footer:
    frame: blank
```

## The `rich_text` section

`rich_text` is the style sheet for markdown-flavoured text runs: a
selector name → style map, with the same omission-means-inherit
semantics as theme elements.

```yaml
rich_text:
  base: inherit                # inherit | default | empty
  selectors:
    strong: { weight: 800 }
    code:
      background: panel
    .warning:                  # `{.warning …}` spans and `:::warning` divs
      color: "#b91c1c"
      background: "mix(paper, #b91c1c, 0.06)"
      padding: [0.25em, 0.5em]
    "#name": { color: accent }   # `{#name …}` ids — quote the key!
```

### Base sheet

- `base: inherit` (the default) overlays the sheet in place where the
  document lands — the theme's current sheet, or the application
  target's for a part.
- `base: default` starts from the built-in sheet (the marquee-parity
  defaults) regardless of what is in place.
- `base: empty` starts from nothing, for full manual control.

Each selector entry overlays the matching base entry per field; a
selector the base doesn't define is added; an entry of `none` removes
one (`selectors: { h1: none }`). One part-file caveat: a selector's
`margin` / `padding` / `border_width` shorthand is wholesale per entry
— a partial shorthand fills its omitted sides with zero.

### Selector keys

Reserved names: `base`, the inline tags `em`, `strong`, `underline`,
`del`, `code`, `sup`, `sub`, `link`, `outline`, the block tags
`paragraph`, `h1`–`h6`, `block_quote`, `list`, `list_ordered`,
`list_item`, `list_item_body`, `code_block`, `hr`, `img`,
`broken_image` — plus custom `.class` and `#id` keys, kept verbatim
with their leading dot or hash. Quote `"#id"` keys: unquoted, `#`
starts a YAML comment.

### Selector fields

Glyph level: `family`, `weight`, `italic`, `width` (font-width
ratio), `size`, `color`, `tracking` (bare number, 1/1000 em),
`underline`, `strikethrough`, `baseline`, `text_stroke`,
`text_stroke_width`, `features`.

Block level: `lineheight`, `align`, `text_direction` (`auto | ltr |
rtl`), `indent`, `hanging`, `margin`, `padding`, `background`,
`border_color`, `border_width`, `border_radius`, `border_type` (a
linetype), `bullet` (a list of marker strings, indexed by nesting
depth and cycling; `[]` suppresses the bullet at every depth),
`skip_inherit` (a list of field names that read the grandparent
instead of the parent: `skip_inherit: [size]`).

### Rich lengths

Inside `rich_text`, lengths use a different vocabulary from the
theme's; the suffix picks the unit:

| YAML | resolves against |
| --- | --- |
| `11pt` | — (absolute) |
| `0.85x` | the parent's value of the same field |
| `1em` | the element's own resolved size |
| `1rem` | the run's base size |

Margins and per-side fields take the same CSS shorthand as theme
margins, over these units. `lineheight` is a bare multiplier (`1.2`)
or `Npt`. Constant-folding arithmetic (`0.5 * 11pt`) applies over all
four units. The default sheet the `base: default` starts from is
serialized in full in the design document, [theme-yaml.md](theme-yaml.md).

## Cascade containers

Recap of the container shapes used above — always semantic names,
never raw indices:

| container | shape | used for |
| --- | --- | --- |
| `PerChannel` | `{ all, x, y, z }` (`theta` / `radius` aliased) | panel grids |
| `Sided` | `{ all, x: { top, bottom }, y: { left, right } }` | strips |
| `PerAxis` | `all` / `x` / `y` / `z` / `x.bottom` / … | axes |
| `Alternating` | `{ all, odd, even }` | table body / columns |
| name map | name → partial | `legend_variants` |

Resolution is most-specific-first and stops at the first
non-inheriting layer, which is what makes a deeper `Set` an exemption
from a subtree `blank` above it.

## Built-in variants

The names `extends` accepts directly:

| name | character |
| --- | --- |
| `default` | the standard light theme |
| `dark` | light-on-dark |
| `minimal` | stripped chrome |
| `classic` | the classic white-panel look |
| `bw` | grayscale |
| `void` | everything blanked; build from nothing |

## Sharing themes

Multi-file themes are a local-development convenience. To share a
theme, ship its **flattened** form: the exporter's full mode
(`export_theme`) resolves the `extends` chain and emits one
self-contained file sealed with `complete: true`. The other export
modes are `export_theme_diff` (only the fields differing from a named
base, emitted with `extends` — what a GUI writes when the user started
from `bw` and moved two sliders) and `export_theme_part` (a sparse
part document; target-relative states like `inherit` spellings do not
survive it).

A folder of theme files becomes a named suite through the host's
registry: files name themselves with the `name:` key, the folder is
indexed by those names (the filename is freeform), and other documents
refer to them as `extends: "@name"`. Registration rejects names that
would be unreachable — a duplicate, a built-in variant's name, a
leading `@`. Registered themes may extend each other by path or by
`@name`.

Round-tripping notes: export uses canonical key order and does not
preserve comments. Cleared fields spell `null` (`none` on colors), so
every built-in variant round-trips exactly. The inherent losses are:
concrete colors emit as 8-bit hex and quantize on re-load, and the
merge-not-replace spots (border arrays, font feature lists, rich-text
selector fields) cannot express removing a base's entries.

## Editor integration

The crate generates a JSON Schema for the format —
`schema/theme-yaml.schema.json` in the repository — which editors
embedding yaml-language-server (VS Code, Positron, Neovim, Zed) use
for linting, hover documentation and autocomplete on theme documents.
Point a file at it with a modeline on the first line:

```yaml
# yaml-language-server: $schema=https://raw.githubusercontent.com/posit-dev/agalma/main/schema/theme-yaml.schema.json

extends: minimal
title:
  font: { weight: 700 }
```

A relative path works too (`$schema=./schema/theme-yaml.schema.json`
from a checkout), and VS Code / Positron users can bind it glob-wide
in settings instead of per file:

```json
"yaml.schemas": {
  "https://raw.githubusercontent.com/posit-dev/agalma/main/schema/theme-yaml.schema.json": ["*.theme.yaml", "themes/**/*.yaml"]
}
```

The schema is generated from the same keyword tables the loader and
exporter share, and CI checks it stays current. It validates
structure — key names, enum words, value shapes, shorthand arity —
but not semantics: named-color resolution, `extends` cycles and the
kind rules are load-time concerns (see
[Troubleshooting](#troubleshooting)). The scalar micro-grammars are
checked with permissive patterns, so the loader remains the authority
on what a length or color string means.

## Troubleshooting

- **Unknown key `…`** — the format errors on unknown keys on purpose;
  the message suggests the nearest valid key ("did you mean
  `panel.border`?").
- **Unknown color `…`** — palette names are validated at load, not
  silently inked. Define the name under `palette.named`, or check
  against the CSS keyword list (a typo that *is* a CSS keyword will
  silently resolve to it).
- **`unsupported api_version "…"`** — the file targets a newer (or
  different-major) format than this build reads (`theme/1.0`). Upgrade
  the consumer, or re-export the theme at the older version.
- **`null` is not allowed here** — resets are for sparse optional
  fields only; on slots use omission or `inherit` / `blank`, on
  margins and plain scalars use omission.
- **`extends` cycle** — theme files (or registry names) extending each
  other in a loop; break the chain.
- **Flow-map quoting** — `{ fill: mix(panel, paper, 0.5) }` fails to
  parse; write `{ fill: "mix(panel, paper, 0.5)" }` or use block
  style.

## Format versioning

The version string is `theme/MAJOR` or `theme/MAJOR.MINOR`.

- **Major** — a change that alters what an existing document *means*:
  removing or renaming a key, narrowing a value grammar, changing
  cascade or merge semantics. A loader rejects any major it does not
  know, full stop.
- **Minor** — a purely additive change: a new optional key, a new enum
  word, a new section. Every document valid at 1.x is valid with
  identical meaning at 1.(x+1).

The loader contract:

- **New loader, old file — guaranteed.** Within a major version, old
  files never need migrating.
- **Old loader, new file — not guaranteed, but explicit.** A 1.0
  loader rejects an `api_version` newer than it knows up front, with
  the unsupported-version message — never a cascade of unknown-key
  errors that hide the real cause.

`api_version` changes only when the format changes; it is unrelated to
the crate version and to the inert `version:` metadata key (which is
the theme's own).
