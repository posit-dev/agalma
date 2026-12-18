//! Folders of drop-in theme files as a host registry: scan a set of
//! directories, index the themes by the `name:` key each file gives
//! itself, and resolve `extends: "@name"` references against it.
//!
//! [`ThemeSearchPath`] is the ordered list of directories a host
//! resolves named themes through, with `$PATH` semantics: earlier
//! directories win, so a user folder can shadow an application folder
//! can shadow a system default. The process-global default
//! ([`add_theme_dir`] / [`scan_global`]) is the shared instance every
//! consumer in one process can contribute to and resolve through, so
//! themes one component registers are visible to every other.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use serde_yaml::Value;

use super::error::{Result, ThemeYamlError};
use super::{ThemeSource, ThemeYamlMeta};

/// An ordered set of directories to resolve named themes through,
/// first directory winning on a name collision — the `$PATH`-style
/// search path behind [`ThemeRegistry`]. Build one explicitly for an
/// isolated registry, or contribute to the process-global default
/// with [`add_theme_dir`].
///
/// Construction is only an ordering of directories; nothing is read
/// until [`scan`](Self::scan), and files added or edited afterwards
/// are picked up by the next scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeSearchPath {
    dirs: Vec<PathBuf>,
}

impl ThemeSearchPath {
    /// An empty search path.
    pub fn new() -> Self {
        Self { dirs: Vec::new() }
    }

    /// The search path the process-global default starts from: the
    /// `AGALMA_THEME_PATH` environment variable (split like `$PATH`),
    /// then the XDG config folder (`$XDG_CONFIG_HOME/agalma/themes`,
    /// or `~/.config/agalma/themes` when unset). Folders that don't
    /// exist are skipped at scan time.
    pub fn from_environment() -> Self {
        let mut dirs: Vec<PathBuf> = std::env::var_os("AGALMA_THEME_PATH")
            .map(|value| std::env::split_paths(&value).collect())
            .unwrap_or_default();
        if let Some(config) = xdg_theme_dir() {
            dirs.push(config);
        }
        Self { dirs }
    }

    /// Insert a directory at environment-variable rank: ahead of the
    /// seeded XDG config folder (matching the order a fresh process
    /// resolves from `AGALMA_THEME_PATH`), after everything else.
    /// Registering the same directory twice is a no-op, like
    /// [`push`](Self::push).
    fn push_env_ranked(&mut self, dir: PathBuf) {
        if self.dirs.contains(&dir) {
            return;
        }
        match self
            .dirs
            .iter()
            .position(|d| Some(d) == xdg_theme_dir().as_ref())
        {
            Some(xdg) => self.dirs.insert(xdg, dir),
            None => self.dirs.push(dir),
        }
    }

    /// Append a directory to the end of the path — the lowest
    /// precedence, so earlier directories shadow it. Registering the
    /// same directory twice is a no-op, so contributors can call this
    /// unconditionally at startup. Comparison is exact, without
    /// canonicalizing — a folder may not exist yet at registration
    /// time.
    pub fn push(&mut self, dir: impl Into<PathBuf>) {
        let dir = dir.into();
        if !self.dirs.contains(&dir) {
            self.dirs.push(dir);
        }
    }

    /// The directories, in resolution order.
    pub fn dirs(&self) -> impl Iterator<Item = &Path> {
        self.dirs.iter().map(PathBuf::as_path)
    }

    /// Whether the path holds no directories.
    pub fn is_empty(&self) -> bool {
        self.dirs.is_empty()
    }

    /// Scan every directory in order and index the themes found into
    /// a [`ThemeRegistry`]. A name claimed by an earlier directory
    /// shadows the same name in a later one; duplicates inside one
    /// directory remain an error. Directories that cannot be read
    /// (notably, seeded defaults that don't exist) are skipped.
    pub fn scan(&self) -> std::result::Result<ThemeRegistry, ThemeYamlError> {
        let mut entries: BTreeMap<String, RegistryEntry> = BTreeMap::new();
        let mut origins: BTreeMap<String, usize> = BTreeMap::new();
        let mut shadowed: Vec<(String, PathBuf)> = Vec::new();
        for (index, dir) in self.dirs.iter().enumerate() {
            let mut files: Vec<PathBuf> = Vec::new();
            let Ok(read) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in read {
                let Ok(entry) = entry else { continue };
                let path = entry.path();
                let is_theme = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e == "yaml" || e == "yml");
                if path.is_file() && is_theme {
                    files.push(path);
                }
            }
            files.sort();
            for path in files {
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let Ok(root) = serde_yaml::from_str::<Value>(&source) else {
                    continue;
                };
                let meta = super::read_meta(&root)
                    .map_err(|e| e.prefixed(&format!("{}", path.display())))?;
                let Some(name) = meta.name.clone() else {
                    continue;
                };
                // A name claimed by an earlier directory is shadowed
                // outright — its own name checks don't apply, so a
                // shadowed file can never fail the scan.
                if let Some(&first) = origins.get(&name) {
                    if first != index {
                        shadowed.push((name, path));
                        continue;
                    }
                    return Err(ThemeYamlError::at(
                        "registry",
                        format!(
                            "duplicate theme name `{name}` in {}: also in {}",
                            dir.display(),
                            path.display()
                        ),
                    ));
                }
                check_name(&name, &path)?;
                origins.insert(name.clone(), index);
                entries.insert(name, RegistryEntry { meta, source, path });
            }
        }
        Ok(ThemeRegistry {
            dirs: self.dirs.clone(),
            entries,
            shadowed,
        })
    }
}

/// The XDG config folder a default search path ends with.
fn xdg_theme_dir() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("agalma").join("themes"))
}

/// [`ThemeRegistry::load_dir`] keeps its strict single-folder
/// behaviour on top of [`ThemeSearchPath::scan`]'s skip-on-failure.
fn require_readable(dir: &Path) -> std::result::Result<(), ThemeYamlError> {
    std::fs::read_dir(dir)
        .map(|_| ())
        .map_err(|e| ThemeYamlError::at("registry", format!("cannot read {}: {e}", dir.display())))
}

/// Reject a registered name that `extends` could never reach.
fn check_name(name: &str, path: &Path) -> std::result::Result<(), ThemeYamlError> {
    if name.starts_with('@') {
        return Err(ThemeYamlError::at(
            "registry",
            format!(
                "{}: theme name `{name}` starts with `@` — the sigil belongs to \
                 `extends`, so the theme would be unreachable",
                path.display()
            ),
        ));
    }
    if super::words::lookup(super::words::BUILTIN_THEMES, name).is_some() {
        return Err(ThemeYamlError::at(
            "registry",
            format!(
                "{}: theme name `{name}` collides with a built-in variant, which \
                 `extends` matches first — the theme would be unreachable",
                path.display()
            ),
        ));
    }
    Ok(())
}

/// A scanned [`ThemeSearchPath`]: the themes it holds, indexed by the
/// `name:` key inside each file. Resolving `extends: "@name"` through
/// [`resolver`](Self::resolver) or [`load`](Self::load) is a snapshot
/// — files added or edited afterwards are picked up by the next scan.
/// Files a scan cannot read, or whose YAML doesn't parse, are skipped
/// silently here — their error surfaces when a document actually
/// extends them, prefixed like any other `extends` failure.
#[derive(Debug)]
pub struct ThemeRegistry {
    dirs: Vec<PathBuf>,
    entries: BTreeMap<String, RegistryEntry>,
    shadowed: Vec<(String, PathBuf)>,
}

/// One registered theme: its parsed metadata and source text, ready
/// to hand to the loader.
#[derive(Debug)]
struct RegistryEntry {
    meta: ThemeYamlMeta,
    source: String,
    path: PathBuf,
}

impl ThemeRegistry {
    /// Scan `dir` for theme files (`*.yaml` / `*.yml`, one level) and
    /// index them by their `name:` keys. A file without a `name:` is
    /// not registered — the key, not the filename, is a theme's
    /// identity here. Equivalent to a [`ThemeSearchPath`] of just
    /// this directory, except the directory itself must be readable.
    pub fn load_dir(dir: impl AsRef<Path>) -> std::result::Result<ThemeRegistry, ThemeYamlError> {
        let dir = dir.as_ref();
        require_readable(dir)?;
        let mut path = ThemeSearchPath::new();
        path.push(dir);
        path.scan()
    }

    /// The registered themes, sorted by name — `(name, metadata,
    /// path)` triples, the listing a theme picker displays.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &ThemeYamlMeta, &Path)> {
        self.entries
            .iter()
            .map(|(name, entry)| (name.as_str(), &entry.meta, entry.path.as_path()))
    }

    /// The search-path directories this registry was scanned from, in
    /// resolution order.
    pub fn dirs(&self) -> impl Iterator<Item = &Path> {
        self.dirs.iter().map(PathBuf::as_path)
    }

    /// The `(name, path)` pairs a scan skipped because an earlier
    /// search-path directory claims the name — for hosts that surface
    /// "N themes shadowed" in their theme picker.
    pub fn shadowed(&self) -> impl Iterator<Item = (&str, &Path)> {
        self.shadowed
            .iter()
            .map(|(name, path)| (name.as_str(), path.as_path()))
    }

    /// The resolver for [`ThemeLoader::resolver`](super::ThemeLoader::resolver):
    /// maps a registered name to its source, with the directory the
    /// theme was found in as the base for its own path-relative
    /// `extends`.
    pub fn resolver(&self) -> impl Fn(&str) -> Option<ThemeSource> + '_ {
        move |name: &str| {
            self.entries.get(name).map(|entry| {
                let dir = entry
                    .path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| PathBuf::from("."));
                ThemeSource::new(entry.source.clone(), dir)
            })
        }
    }

    /// Load the document registered under `name`. Registry documents
    /// may extend built-ins, paths (resolved against the directory the
    /// document was found in) or other registered names; a cycle is a
    /// load error. The result is a theme or a part per the document's
    /// own kind — see [`super::LoadedTheme`].
    pub fn load(&self, name: &str) -> Result<super::LoadedTheme> {
        let Some(entry) = self.entries.get(name) else {
            return Err(ThemeYamlError::at(
                "registry",
                format!("unknown theme `{name}` — the registry holds no such entry"),
            ));
        };
        let root: Value = serde_yaml::from_str(&entry.source)
            .map_err(|e| ThemeYamlError::at(format!("registry.{name}"), e.to_string()))?;
        let dir = entry
            .path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let mut stack = Vec::new();
        // Seed the name stack with this entry, so a theme extending
        // itself by name reports the cycle.
        let mut names = vec![name.to_string()];
        super::load_value(
            &root,
            &dir,
            &mut stack,
            &mut names,
            Some(&self.resolver()),
            None,
        )
        .map(super::Inner::into_loaded)
        // Name the file the failing document came from — the registry
        // indexed it, the caller may never have seen it.
        .map_err(|e| e.prefixed(&format!("{}", entry.path.display())))
    }

    /// [`ThemeRegistry::load`], requiring a theme-kind document.
    pub fn load_theme(&self, name: &str) -> Result<super::Theme> {
        match self.load(name)? {
            super::LoadedTheme::Theme(theme) => Ok(theme),
            super::LoadedTheme::Part(_) => Err(ThemeYamlError::at(
                "registry",
                format!("`{name}` is a theme part, not a complete theme"),
            )),
        }
    }

    /// [`ThemeRegistry::load`], requiring a part-kind document.
    pub fn load_part(&self, name: &str) -> Result<super::ThemePart> {
        match self.load(name)? {
            super::LoadedTheme::Part(part) => Ok(part),
            super::LoadedTheme::Theme(_) => Err(ThemeYamlError::at(
                "registry",
                format!("`{name}` is a complete theme, not a theme part"),
            )),
        }
    }

    /// The registered theme's kind, classified by the same rule
    /// [`load`](Self::load) applies — `complete: true` or an `extends`
    /// that bottoms out at a theme is a theme; anything else is a
    /// part — but without loading it: the classification reads the
    /// scanned source's top-level keys and follows `extends` through
    /// the registry and the filesystem, so a picker can filter its
    /// entries cheaply. A document whose `extends` cannot be resolved
    /// classifies as a part; the actual error surfaces on `load`, as
    /// it does for files the scan skipped.
    pub fn kind(&self, name: &str) -> Option<ThemeKind> {
        let entry = self.entries.get(name)?;
        let mut seen = vec![name.to_string()];
        Some(classify_source(&entry.source, &entry.path, self, &mut seen))
    }
}

/// What a theme document loads as, per the kind rule in the module
/// docs: a complete theme, or a sparse override part. Classification
/// ([`ThemeRegistry::kind`]) answers the same question the loader
/// would, short of documents whose `extends` is unresolvable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    /// A complete theme — standalone, or a layer over a theme base.
    Theme,
    /// A sparse override part.
    Part,
}

/// The kind rule applied to a scanned source, following `extends`:
/// a `complete: true` key or an `extends` that resolves to a theme
/// makes a theme. `seen` carries the names already visited, so a
/// cycle classifies as a part rather than recursing — the cycle
/// itself is a load error, reported by `load`.
fn classify_source(
    source: &str,
    path: &Path,
    registry: &ThemeRegistry,
    seen: &mut Vec<String>,
) -> ThemeKind {
    let Ok(root) = serde_yaml::from_str::<Value>(source) else {
        return ThemeKind::Part;
    };
    let map = root.as_mapping();
    let key = |k: &str| map.and_then(|m| m.get(Value::from(k)));
    if key("complete").and_then(Value::as_bool) == Some(true) {
        return ThemeKind::Theme;
    }
    let Some(extends) = key("extends").and_then(Value::as_str) else {
        return ThemeKind::Part;
    };
    let extends = extends.trim();
    if super::words::lookup(super::words::BUILTIN_THEMES, extends).is_some() {
        return ThemeKind::Theme;
    }
    if let Some(name) = extends.strip_prefix('@') {
        let Some(entry) = registry.entries.get(name) else {
            return ThemeKind::Part;
        };
        if seen.iter().any(|n| n == name) {
            return ThemeKind::Part;
        }
        seen.push(name.to_string());
        return classify_source(&entry.source, &entry.path, registry, seen);
    }
    // A path `extends` resolves against the extending document's
    // directory, as it does for the loader.
    let dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let target = dir.join(extends);
    let Ok(source) = std::fs::read_to_string(&target) else {
        return ThemeKind::Part;
    };
    if seen.iter().any(|n| n == extends) {
        return ThemeKind::Part;
    }
    seen.push(extends.to_string());
    classify_source(&source, &target, registry, seen)
}

/// The process-global search path, seeded from the environment (see
/// [`ThemeSearchPath::from_environment`]) on first use.
fn global() -> &'static RwLock<ThemeSearchPath> {
    static GLOBAL: OnceLock<RwLock<ThemeSearchPath>> = OnceLock::new();
    GLOBAL.get_or_init(|| RwLock::new(ThemeSearchPath::from_environment()))
}

/// Append a directory to the process-global theme search path, at the
/// lowest precedence. Contribute early — at startup, before any theme
/// load — so every consumer in the process resolves against the same
/// set of folders; a directory added after a scan is picked up by the
/// next [`scan_global`].
pub fn add_theme_dir(dir: impl Into<PathBuf>) {
    global()
        .write()
        .expect("theme search path poisoned")
        .push(dir);
}

/// Scan the process-global theme search path into a [`ThemeRegistry`]
/// — the standard resolver for an application whose components (or
/// the libraries it embeds) each contributed their theme folders
/// through [`add_theme_dir`].
pub fn scan_global() -> std::result::Result<ThemeRegistry, ThemeYamlError> {
    global().read().expect("theme search path poisoned").scan()
}

/// Register a theme directory both for this process and for any
/// future one that inherits the environment: appends `dir` to the
/// `AGALMA_THEME_PATH` environment variable (unless it is already
/// there) and to the process-global search path — the idempotent
/// variant of [`add_theme_dir`] for a component that spawns helpers
/// or wants its contribution to survive an exec. `AGALMA_THEME_PATH`
/// entries rank ahead of the XDG config folder, so an exported
/// directory takes precedence over `~/.config/agalma/themes` — both
/// here and in any future process that inherits the variable.
///
/// Like every `std::env::set_var` caller, this mutates process-wide
/// state: call it at startup, before spawning threads that read the
/// environment.
pub fn export_theme_dir(dir: impl Into<PathBuf>) -> std::result::Result<(), ThemeYamlError> {
    let dir = dir.into();
    let mut paths: Vec<PathBuf> = std::env::var_os("AGALMA_THEME_PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    if !paths.contains(&dir) {
        paths.push(dir.clone());
        let joined = std::env::join_paths(&paths).map_err(|_| {
            ThemeYamlError::at(
                "registry",
                format!(
                    "cannot put {} into AGALMA_THEME_PATH: it contains the path separator",
                    dir.display()
                ),
            )
        })?;
        // Startup-only by contract, like every environment mutation.
        std::env::set_var("AGALMA_THEME_PATH", joined);
    }
    global()
        .write()
        .expect("theme search path poisoned")
        .push_env_ranked(dir);
    Ok(())
}
