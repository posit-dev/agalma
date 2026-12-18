//! YAML theme loader and exporter — reads and writes the
//! hand-authorable theme format specified in `docs/theme-yaml.md`.
//!
//! Every document parses to a sparse [`ThemePart`] first — omission
//! means "no opinion", `blank` hides a slot (or a whole subtree),
//! `field: null` clears a field. What the loader returns depends on
//! the document's `complete` key and what its `extends` points at:
//!
//! - `complete: true` — a [`Theme`]: the part merged over
//!   [`Theme::null`] (no `extends`), or over the extended theme.
//! - `extends` a built-in variant or a complete file — a [`Theme`]:
//!   the part merged over it.
//! - otherwise — a [`ThemePart`]. `extends` may still name another
//!   *part* file, which composes underneath (part over part).
//!
//! A part applies onto any theme with [`Theme::merge`], or per plot
//! through a consumer's sparse override mechanism.
//!
//! [`load_theme`] and [`load_theme_part`] read a source string and
//! project the result one way each, erroring on the other kind with a
//! pointer to the right loader. [`ThemeLoader`] is the general entry:
//! a source string or a file, an optional host registry for
//! `extends: "@name"`, and the document's [`ThemeYamlMeta`] alongside
//! the result.
//!
//! Colors referencing named palette entries the file doesn't define
//! pass through at parse time — a part may legitimately name a color
//! only the application target defines. Documents that load as themes
//! are validated after the merge: an unknown name or a reference
//! cycle is a load error there.
//!
//! The YAML parsing is `serde_yaml`'s; the color / length / margin /
//! linetype micro-grammars are hand-written in `scalar`, and the
//! keyword tables the loader and the exporter share live in `words`.
//!
//! # Editor support
//!
//! [`theme_schema_json`] emits the format's JSON Schema (draft-07),
//! generated from the same `words` tables the loader reads. Any
//! editor embedding yaml-language-server (VS Code, Positron, Neovim,
//! Zed) lints, completes and documents theme documents against it;
//! the committed copy lives at `schema/theme-yaml.schema.json` in the
//! repository, and `docs/theme-yaml-reference.md` shows how to point
//! files at it. The schema checks structure — keys, enums, shapes —
//! while the loader remains the authority on semantics (named-color
//! resolution, `extends` chains, the kind rules).
//! The section parsers mirror the theme tree: `palette`, `element`,
//! `axis`, `plot`, `legend` (with the strips), `geom`, `table`,
//! `scales` and `rich`; the exporter's emitters live under `export`
//! on the same boundaries.

mod axis;
mod element;
mod error;
mod export;
mod filter;
mod geom;
mod legend;
mod palette;
mod plot;
mod registry;
mod rich;
mod scalar;
mod scales;
mod schema;
mod table;
mod value;
mod words;

use std::path::{Path, PathBuf};

use serde_yaml::Value;

pub use error::ThemeYamlError;
pub use export::{
    export_theme, export_theme_diff, export_theme_part, export_theme_part_diff, with_meta,
};
pub use registry::{
    add_theme_dir, export_theme_dir, scan_global, ThemeKind, ThemeRegistry, ThemeSearchPath,
};
pub use schema::theme_schema_json;

use element::Sparse;
use error::Result;
use value::Map;

use crate::theme::plot::PlotThemePart;
use crate::theme::table::TableThemePart;
use crate::theme::{Palette, Theme, ThemeColor, ThemePart};

/// The `api_version` value this build reads. Optional in a document —
/// the loader enforces it when present and errors on anything else,
/// so a format change fails with a clear message rather than a later
/// unknown-key error. The exporter always emits it.
pub const API_VERSION: &str = "theme/1.0";

/// Validate an `api_version` header against the format this build
/// reads: `theme/MAJOR[.MINOR]`, rejecting a different major or a
/// newer minor — the up-front error that keeps a too-new file from
/// surfacing as a cascade of unknown-key errors.
fn check_api_version(s: &str) -> Result<()> {
    let parsed = s.strip_prefix("theme/").and_then(|rest| {
        let (major, minor) = rest.split_once('.').unwrap_or((rest, "0"));
        let major: u32 = major.parse().ok()?;
        let minor: u32 = minor.parse().ok()?;
        Some((major, minor))
    });
    if parsed != Some((1, 0)) {
        return Err(ThemeYamlError::at(
            "api_version",
            format!("unsupported api_version `{s}` — this build reads `{API_VERSION}`"),
        ));
    }
    Ok(())
}

/// Metadata a theme document may carry about itself (`name`,
/// `description`, `version`). Inert: parsed and handed back to the
/// caller, never consulted during loading — nothing in the document
/// or the theme resolves against it. A GUI theme editor reads it for
/// display names; the exporters do not emit it, since a `Theme` does
/// not carry it — [`with_meta`] splices it into an exported document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeYamlMeta {
    /// The document's display name, if it carries one.
    pub name: Option<String>,
    /// A free-text description.
    pub description: Option<String>,
    /// A version tag — string or number in the file, held as a string.
    pub version: Option<String>,
}

/// What a theme document loads as: a complete theme, or a sparse
/// override part. See the module docs for the kind rules.
/// `Theme` is large (the whole tree), so the enum is large — the
/// loader's recursion moves the boxed `Inner` instead; this shape
/// materializes once at the boundary.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum LoadedTheme {
    /// A complete theme — the document's part merged over its base.
    Theme(Theme),
    /// A sparse override part, ready for `Theme::merge` or a
    /// consumer's per-plot override.
    Part(ThemePart),
}

/// The boxed shape the recursive loader moves: a `LoadedTheme` is
/// tens of KB, and by-value frames that size multiply through an
/// `extends` chain's recursion. Everything internal moves boxed; the
/// public enum materializes once at the boundary.
enum Inner {
    /// A complete theme, boxed.
    Theme(Box<Theme>),
    /// A sparse override part, boxed.
    Part(Box<ThemePart>),
}

impl Inner {
    /// Materialize the public loaded form.
    fn into_loaded(self) -> LoadedTheme {
        match self {
            Inner::Theme(theme) => LoadedTheme::Theme(*theme),
            Inner::Part(part) => LoadedTheme::Part(*part),
        }
    }
}

/// The source of a theme an `extends: "@name"` reference resolved
/// to: the document text plus the directory its own path-relative
/// `extends` resolve against (`None` inherits the extending
/// document's directory, the right default for sources with no
/// filesystem home).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSource {
    /// The referenced document's text.
    pub source: String,
    /// The directory its own path-relative `extends` resolve against.
    pub dir: Option<PathBuf>,
}

impl ThemeSource {
    /// A source with an explicit base directory.
    pub fn new(source: impl Into<String>, dir: impl Into<PathBuf>) -> Self {
        Self {
            source: source.into(),
            dir: Some(dir.into()),
        }
    }
}

impl From<String> for ThemeSource {
    /// A source with no base directory of its own.
    fn from(source: String) -> Self {
        Self { source, dir: None }
    }
}

impl From<&str> for ThemeSource {
    /// A source with no base directory of its own.
    fn from(source: &str) -> Self {
        Self {
            source: source.to_string(),
            dir: None,
        }
    }
}

/// A host registry resolver: maps the name of an `extends: "@name"`
/// reference to that theme's [`ThemeSource`], or `None` when the
/// registry doesn't hold it.
type Resolver<'a> = &'a dyn Fn(&str) -> Option<ThemeSource>;

// ─── Entry points ────────────────────────────────────────────────────────────

/// Parse a theme YAML document into a [`Theme`]. The document must be
/// theme-kind — `complete: true`, or `extends` naming a built-in
/// variant or another theme; a theme *part* document is a load error
/// here (use [`load_theme_part`]). `extends:` file paths resolve
/// relative to the current working directory — load through
/// [`ThemeLoader::file`] when the source lives on disk, and through
/// [`ThemeLoader::resolver`] for `extends: "@name"` references.
///
/// Loaders follow `extends:` to any readable path, so they are for
/// documents the caller trusts; a host serving untrusted themes
/// should resolve them through a registry and keep its documents on
/// `@name` references.
pub fn load_theme(source: &str) -> std::result::Result<Theme, ThemeYamlError> {
    ThemeLoader::source(source).load_theme()
}

/// Parse a theme YAML document into a sparse [`ThemePart`] override,
/// ready for `Theme::merge` or a consumer's per-plot override. The
/// document must be part-kind — no `complete: true`, and `extends`
/// (if any) naming another part; a theme document is a load error
/// here (use [`load_theme`]).
pub fn load_theme_part(source: &str) -> std::result::Result<ThemePart, ThemeYamlError> {
    ThemeLoader::source(source).load_part()
}

/// Where a [`ThemeLoader`] reads its document from.
#[derive(Debug, Clone)]
enum Input<'a> {
    /// Document text; path-relative `extends` resolve against the
    /// current working directory.
    Source(&'a str),
    /// A file; path-relative `extends` resolve against its directory.
    File(PathBuf),
}

/// A configured theme load: the document — source text or a file —
/// and the host registry `extends: "@name"` references resolve
/// through. [`load`](Self::load) returns whatever kind the document
/// is, with its [`ThemeYamlMeta`]; [`load_theme`](Self::load_theme)
/// and [`load_part`](Self::load_part) require one kind and error on
/// the other.
///
/// ```no_run
/// # use agalma::yaml::{ThemeLoader, ThemeRegistry};
/// let registry = ThemeRegistry::load_dir("themes")?;
/// let theme = ThemeLoader::file("my-theme.yaml")
///     .resolver(&registry.resolver())
///     .load_theme()?;
/// # Ok::<(), agalma::yaml::ThemeYamlError>(())
/// ```
#[must_use]
#[derive(Clone)]
pub struct ThemeLoader<'a> {
    input: Input<'a>,
    resolver: Option<Resolver<'a>>,
}

impl std::fmt::Debug for ThemeLoader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThemeLoader")
            .field("input", &self.input)
            .field("resolver", &self.resolver.map(|_| ".."))
            .finish()
    }
}

impl<'a> ThemeLoader<'a> {
    /// Load from document text. `extends:` file paths resolve relative
    /// to the current working directory.
    pub fn source(source: &'a str) -> Self {
        Self {
            input: Input::Source(source),
            resolver: None,
        }
    }

    /// Load from a file. `extends:` paths resolve relative to the
    /// file's own directory, recursively; a cycle is a load error.
    pub fn file(path: impl AsRef<Path>) -> Self {
        Self {
            input: Input::File(path.as_ref().to_path_buf()),
            resolver: None,
        }
    }

    /// Resolve `extends: "@name"` through a host registry: `resolver`
    /// maps a name to the named document's [`ThemeSource`], or `None`
    /// when the registry doesn't hold it. A registry document may
    /// itself extend built-ins, paths (resolved against the source's
    /// own base directory) or further `@name`s; a cycle through names
    /// is a load error. Without a resolver, any `@name` is a load
    /// error. [`ThemeRegistry::resolver`] is the standard one.
    pub fn resolver(mut self, resolver: &'a dyn Fn(&str) -> Option<ThemeSource>) -> Self {
        self.resolver = Some(resolver);
        self
    }

    /// Load the document as whatever kind it is — see the module docs
    /// for the kind rules — together with its [`ThemeYamlMeta`].
    pub fn load(&self) -> std::result::Result<(LoadedTheme, ThemeYamlMeta), ThemeYamlError> {
        let mut stack = Vec::new();
        let mut names = Vec::new();
        let mut meta = ThemeYamlMeta::default();
        let loaded = match &self.input {
            Input::Source(source) => {
                let root: Value = serde_yaml::from_str(source)
                    .map_err(|e| ThemeYamlError::at("", e.to_string()))?;
                load_value(
                    &root,
                    Path::new("."),
                    &mut stack,
                    &mut names,
                    self.resolver,
                    Some(&mut meta),
                )?
            }
            Input::File(path) => {
                let canonical = std::fs::canonicalize(path).map_err(|e| {
                    ThemeYamlError::at("", format!("cannot read {}: {e}", path.display()))
                })?;
                load_file(
                    &canonical,
                    &mut stack,
                    &mut names,
                    self.resolver,
                    Some(&mut meta),
                )?
            }
        };
        Ok((loaded.into_loaded(), meta))
    }

    /// Load a theme-kind document into a [`Theme`]; a part document is
    /// a load error pointing at [`load_part`](Self::load_part).
    pub fn load_theme(&self) -> std::result::Result<Theme, ThemeYamlError> {
        match self.load()?.0 {
            LoadedTheme::Theme(theme) => Ok(theme),
            LoadedTheme::Part(_) => Err(ThemeYamlError::at(
                "",
                "this document is a theme part (no `complete: true`, and no theme behind \
                 `extends`) — load it with load_theme_part (or ThemeLoader::load_part) and \
                 apply it with Theme::merge or a per-plot override",
            )),
        }
    }

    /// Load a part-kind document into a sparse [`ThemePart`]; a theme
    /// document is a load error pointing at
    /// [`load_theme`](Self::load_theme).
    pub fn load_part(&self) -> std::result::Result<ThemePart, ThemeYamlError> {
        match self.load()?.0 {
            LoadedTheme::Part(part) => Ok(part),
            LoadedTheme::Theme(_) => Err(ThemeYamlError::at(
                "",
                "this document is a complete theme (`complete: true`, or a theme behind \
                 `extends`) — load it with load_theme (or ThemeLoader::load_theme)",
            )),
        }
    }
}

/// Load one canonical file, guarding against `extends` cycles.
fn load_file(
    path: &Path,
    stack: &mut Vec<PathBuf>,
    names: &mut Vec<String>,
    resolver: Option<Resolver>,
    meta: Option<&mut ThemeYamlMeta>,
) -> Result<Inner> {
    if stack.iter().any(|p| p == path) {
        let mut chain: Vec<String> = stack.iter().map(|p| p.display().to_string()).collect();
        chain.push(path.display().to_string());
        return Err(ThemeYamlError::at(
            "extends",
            format!("extends cycle: {}", chain.join(" → ")),
        ));
    }
    let source = std::fs::read_to_string(path)
        .map_err(|e| ThemeYamlError::at("", format!("cannot read {}: {e}", path.display())))?;
    let root: Value =
        serde_yaml::from_str(&source).map_err(|e| ThemeYamlError::at("", e.to_string()))?;
    stack.push(path.to_path_buf());
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let result = load_value(&root, &dir, stack, names, resolver, meta);
    stack.pop();
    result
}

/// One metadata value as a string: `name` and `description` are
/// strings; `version` also accepts a number.
fn meta_string(v: &Value, key: &str) -> Result<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) if key == "version" => Ok(n.to_string()),
        _ if key == "version" => Err(ThemeYamlError::at(key, "expected a string or number")),
        _ => Err(ThemeYamlError::at(key, "expected a string")),
    }
}

/// The inert metadata keys of a parsed document, for the registry
/// scan — reads the keys without validating the rest of the document.
pub(crate) fn read_meta(root: &Value) -> Result<ThemeYamlMeta> {
    let mut meta = ThemeYamlMeta::default();
    let Value::Mapping(map) = root else {
        return Ok(meta);
    };
    for key in ["name", "description", "version"] {
        if let Some(v) = map.get(Value::String(key.into())) {
            let s = meta_string(v, key)?;
            match key {
                "name" => meta.name = Some(s),
                "description" => meta.description = Some(s),
                _ => meta.version = Some(s),
            }
        }
    }
    Ok(meta)
}

/// Parse one document: validate the format header, collect the inert
/// metadata keys (kept only for the outermost document), resolve
/// `extends`, and parse the document's sections into a sparse part —
/// the kind rule then decides what the document loads as.
fn load_value(
    root: &Value,
    dir: &Path,
    stack: &mut Vec<PathBuf>,
    names: &mut Vec<String>,
    resolver: Option<Resolver>,
    mut meta: Option<&mut ThemeYamlMeta>,
) -> Result<Inner> {
    if matches!(root, Value::Null) {
        return Err(ThemeYamlError::at(
            "",
            "the document is empty — a theme file needs at least one key",
        ));
    }
    let mut map = Map::track("", root)?;
    // The format header is validated before anything else: a file
    // from a newer format may give `extends` different semantics too.
    if let Some(v) = map.take("api_version")? {
        // A non-string version (a bare float, say) is unsupported in
        // the same way a newer one is — the message names the
        // expected shape either way.
        let s = value::as_str(v, "api_version").unwrap_or("<not a string>");
        check_api_version(s)?;
    }
    let complete = map.take_bool("complete")?;
    for key in ["name", "description", "version"] {
        if let Some(v) = map.take(key)? {
            let s = meta_string(v, key)?;
            if let Some(meta) = &mut meta {
                match key {
                    "name" => meta.name = Some(s),
                    "description" => meta.description = Some(s),
                    _ => meta.version = Some(s),
                }
            }
        }
    }
    let target = resolve_extends(&mut map, dir, stack, names, resolver)?;
    let mut part = Box::new(ThemePart::default());
    apply_sections(&mut part, &mut map, target.as_ref())?;
    finish_document(complete, target, part)
}

/// The kind rule: what a document loads as, given its `complete`
/// key, what its `extends` resolved to, and its parsed part.
fn finish_document(
    complete: Option<bool>,
    target: Option<Inner>,
    part: Box<ThemePart>,
) -> Result<Inner> {
    match (complete, target) {
        (Some(true), None) => theme_result(Box::new(Theme::null().merge(&part))),
        (Some(true), Some(Inner::Theme(base))) => theme_result(Box::new(base.merge(&part))),
        (Some(true), Some(Inner::Part(_))) => Err(ThemeYamlError::at(
            "complete",
            "`complete: true` needs a theme base, but the `extends` target is a theme part",
        )),
        (Some(false), Some(Inner::Theme(_))) => Err(ThemeYamlError::at(
            "complete",
            "a document extending a theme is complete by construction — drop \
             `complete: false`, or extend a theme part",
        )),
        (None, Some(Inner::Theme(base))) => theme_result(Box::new(base.merge(&part))),
        (_, Some(Inner::Part(base))) => Ok(Inner::Part(Box::new(part.merged_over(&base)))),
        (_, None) => Ok(Inner::Part(part)),
    }
}

/// A theme-producing load is validated whole before it is returned
/// (see [`palette::validate_theme`]).
fn theme_result(theme: Box<Theme>) -> Result<Inner> {
    palette::validate_theme(&theme)?;
    Ok(Inner::Theme(theme))
}

/// The base an `extends` resolves to: a built-in variant by name, a
/// host-registry document by `@name`, or another file by path.
/// `None` when the document has no `extends` key.
fn resolve_extends(
    map: &mut Map,
    dir: &Path,
    stack: &mut Vec<PathBuf>,
    names: &mut Vec<String>,
    resolver: Option<Resolver>,
) -> Result<Option<Inner>> {
    let Some(extends) = map.take("extends")? else {
        return Ok(None);
    };
    let name = value::as_str(extends, "extends")?;
    if let Some(build) = words::lookup(words::BUILTIN_THEMES, name) {
        return Ok(Some(Inner::Theme(Box::new(build()))));
    }
    if let Some(at) = name.strip_prefix('@') {
        return load_resolved(at, dir, stack, names, resolver)
            .map(Some)
            .map_err(|e| e.prefixed(&format!("extends @{at}")));
    }
    let path = dir.join(name);
    let canonical = std::fs::canonicalize(&path).map_err(|e| {
        ThemeYamlError::at("extends", format!("cannot read {}: {e}", path.display()))
    })?;
    load_file(&canonical, stack, names, resolver, None)
        .map(Some)
        .map_err(|e| e.prefixed(&format!("extends {name}")))
}

/// Resolve an `extends: "@name"` through the host registry, guarding
/// against name cycles. The resolved document's own path-relative
/// `extends` resolve against the extending document's directory.
fn load_resolved(
    at: &str,
    dir: &Path,
    stack: &mut Vec<PathBuf>,
    names: &mut Vec<String>,
    resolver: Option<Resolver>,
) -> Result<Inner> {
    let Some(resolver) = resolver else {
        return Err(ThemeYamlError::at(
            "extends",
            format!(
                "`@{at}` names a host-registry theme, but no resolver was given — \
                 set one with ThemeLoader::resolver"
            ),
        ));
    };
    let Some(theme_source) = resolver(at) else {
        return Err(ThemeYamlError::at(
            "extends",
            format!("unknown theme `@{at}` — the registry returned nothing for it"),
        ));
    };
    let dir = theme_source.dir.unwrap_or_else(|| dir.to_path_buf());
    let source = theme_source.source;
    if names.iter().any(|n| n == at) {
        let mut chain: Vec<String> = names.iter().map(|n| format!("@{n}")).collect();
        chain.push(format!("@{at}"));
        return Err(ThemeYamlError::at(
            "extends",
            format!("extends cycle: {}", chain.join(" → ")),
        ));
    }
    let root: Value =
        serde_yaml::from_str(&source).map_err(|e| ThemeYamlError::at("", e.to_string()))?;
    names.push(at.to_string());
    let result = load_value(&root, &dir, stack, names, Some(resolver), None);
    names.pop();
    result
}

// ─── Sections ────────────────────────────────────────────────────────────────

/// The palette element colors parse against: symbolic anchors and
/// `Named` references need nothing concrete, and a name the file
/// doesn't define passes through to resolution at application time.
const EMPTY_PALETTE: Palette = Palette {
    paper: zygos::color::Color::BLACK,
    ink: zygos::color::Color::BLACK,
    accent: zygos::color::Color::BLACK,
    named: std::collections::BTreeMap::new(),
};

/// Parse a value that must be a map (the root elements are not
/// element slots, so `blank` is not meaningful on them).
fn parse_required_map<T: element::IntoPart>(
    value: &Value,
    palette: &Palette,
    path: &str,
    parse: impl Fn(&mut Map, &Palette, &str) -> Result<Sparse<T>>,
) -> Result<T::Part> {
    let mut map = Map::track(path, value)?;
    parse(&mut map, palette, path).map(Sparse::into_part)
}

/// Apply every theme section the file sets onto the part.
fn apply_sections(part: &mut ThemePart, map: &mut Map, base: Option<&Inner>) -> Result<()> {
    let mut parse_palette = EMPTY_PALETTE.clone();
    // Seed the names the `extends` base defines, so a reference to
    // one parses as a palette name — and outranks a CSS keyword of
    // the same spelling, per the spec's lookup order. The seed values
    // are placeholders: parsing is symbolic and only name recognition
    // reads this map.
    match base {
        Some(Inner::Theme(theme)) => {
            for name in theme.palette.named.keys() {
                parse_palette.named.insert(name.clone(), ThemeColor::Ink);
            }
        }
        Some(Inner::Part(base_part)) => {
            if let Some(palette) = &base_part.palette {
                for (name, def) in &palette.named {
                    if def.is_some() {
                        parse_palette.named.insert(name.clone(), ThemeColor::Ink);
                    }
                }
            }
        }
        None => {}
    }
    palette::apply_palette(part, map, &mut parse_palette)?;
    let palette = &parse_palette;

    if let Some(v) = map.take("text")? {
        part.text = Some(parse_required_map(
            v,
            palette,
            "text",
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("line")? {
        part.line = Some(parse_required_map(
            v,
            palette,
            "line",
            element::parse_line_element,
        )?);
    }
    if let Some(v) = map.take("rect")? {
        part.rect = Some(parse_required_map(
            v,
            palette,
            "rect",
            element::parse_rect_element,
        )?);
    }
    if let Some(v) = map.take("title")? {
        part.title = Some(element::parse_slot(
            v,
            palette,
            "title",
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("subtitle")? {
        part.subtitle = Some(element::parse_slot(
            v,
            palette,
            "subtitle",
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("caption")? {
        part.caption = Some(element::parse_slot(
            v,
            palette,
            "caption",
            element::parse_text_element,
        )?);
    }
    if let Some(v) = map.take("text_align_to")? {
        part.text_align_to = Some(scalar::parse_align_to(v, "text_align_to")?);
    }
    if let Some(v) = map.take("background")? {
        part.background = Some(element::parse_slot(
            v,
            palette,
            "background",
            element::parse_rect_element,
        )?);
    }
    if let Some(v) = map.take("margin")? {
        part.margin = Some(scalar::parse_margin_part(v, "margin")?);
    }
    if let Some(v) = map.take("padding")? {
        part.padding = Some(scalar::parse_margin_part(v, "padding")?);
    }
    if let Some(s) = map.take_str("locale")? {
        part.locale = Some(zygos::Locale::from(s.to_string()));
    }
    if let Some(v) = map.take("scales")? {
        scales::parse_scales(part, v, palette)?;
    }
    if let Some(v) = map.take("rich_text")? {
        rich::parse_rich_text(part, v, palette)?;
    }
    if let Some(v) = map.take("plot")? {
        let mut plot = PlotThemePart::default();
        plot::parse_plot(&mut plot, v, palette)?;
        part.plot = Some(plot);
    }
    if let Some(v) = map.take("table")? {
        let mut table_part = TableThemePart::default();
        table::parse_table(&mut table_part, v, palette)?;
        part.table = Some(table_part);
    }
    map.finish()?;
    Ok(())
}
