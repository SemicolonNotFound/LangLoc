//! The .langloc translation file, and conversions to and from the text files games use.
//! One format for everything: the dev's project and the files sent to translators are all packs.
//! Games never read .langloc: export writes their own files back (JSON, CSV, PO, XLIFF...).

pub mod arb;
pub mod chrome;
pub mod csv;
pub mod files;
pub mod jsonkv;
pub mod merge;
pub mod catalog;
mod pack;
pub mod po;
pub mod records;
pub mod xliff;

pub use pack::*;

use files::Layout;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Extensions the app opens.
pub const FILE_TYPES: &[&str] = &["langloc", "json", "arb", "csv", "tsv", "po", "pot", "xlf", "xliff"];

/// For tables (CSV, JSON records): which column is the key, which is context, and which language each text column is.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Mapping {
    /// JSON only: where the records are, "" for the whole file.
    #[serde(default)]
    pub records: String,
    /// Column with the key. In JSON, "" means the object's own key.
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub context: Option<String>,
    /// Column → language code.
    #[serde(default)]
    pub langs: IndexMap<String, String>,
}

/// What a file or folder holds, before importing it.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Scan {
    pub kind: String,
    /// Languages found: one file each, or one column each.
    pub languages: Vec<String>,
    /// The most likely original language.
    pub source: Option<String>,
    /// The opened file's own language, when its name or content says it.
    pub language: Option<String>,
    /// Tables: every column, and a guess of what each one is.
    pub fields: Vec<String>,
    pub mapping: Option<Mapping>,
    /// The file to import (a folder is read through one of its files).
    pub file: PathBuf,
}

/// The choices made in the import dialog.
#[derive(Deserialize, Debug, Default, Clone)]
pub struct Options {
    /// The original language.
    pub source: String,
    /// Other languages to bring in.
    #[serde(default)]
    pub languages: Vec<String>,
    /// The language of a file whose name does not say it.
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub mapping: Option<Mapping>,
}

pub fn scan(path: &Path) -> Result<Scan, String> {
    let file = if path.is_dir() {
        match representative(path) {
            Some(f) => f,
            None => return Ok(Scan { kind: "none".into(), file: path.into(), ..Default::default() }),
        }
    } else {
        path.to_path_buf()
    };
    let kind = kind_of(&file)?;
    let mut s = match kind {
        "langloc" => Scan::default(),
        "catalog" => catalog::scan(&file)?,
        "json" => jsonkv::scan(&file)?,
        "arb" => arb::scan(&file)?,
        "chrome" => chrome::scan(&file)?,
        "csv" => csv::scan(&file)?,
        "records" => records::scan(&file)?,
        "po" => po::scan(&file)?,
        "xliff" => xliff::scan(&file)?,
        _ => unreachable!(),
    };
    s.kind = kind.into();
    s.file = file;
    Ok(s)
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let kind = kind_of(file)?;
    if o.source.trim().is_empty() && kind != "catalog" {
        return Err("choose the original language".into());
    }
    match kind {
        "catalog" => catalog::import(if file.is_dir() { file } else { file.parent().unwrap_or(file) }),
        "json" => jsonkv::import(file, o),
        "arb" => arb::import(file, o),
        "chrome" => chrome::import(file, o),
        "csv" => csv::import(file, o),
        "records" => records::import(file, o),
        "po" => po::import(file, o),
        "xliff" => xliff::import(file, o),
        _ => Err("open .langloc files directly".into()),
    }
}

/// Writes the pack back in the format it was imported from, into `dir` (the original folder, or another one).
pub fn export(pack: &Pack, dir: &Path) -> Result<(), String> {
    match pack.origin.as_ref().and_then(|o| o.get("format")).and_then(Value::as_str) {
        Some("catalog") => catalog::export(pack, dir),
        Some("json") => jsonkv::export(pack, dir),
        Some("arb") => arb::export(pack, dir),
        Some("chrome") => chrome::export(pack, dir),
        Some("csv") => csv::export(pack, dir),
        Some("records") => records::export(pack, dir),
        Some("po") => po::export(pack, dir),
        Some("xliff") => xliff::export(pack, dir),
        _ => Err("this project was not imported from game files".into()),
    }
}

fn ext_of(f: &Path) -> String {
    f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn kind_of(f: &Path) -> Result<&'static str, String> {
    if f.is_dir() && catalog::is_project(f) {
        return Ok("catalog");
    }
    let name = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    Ok(match ext_of(f).as_str() {
        "langloc" => "langloc",
        "arb" => "arb",
        "csv" | "tsv" => "csv",
        "po" | "pot" => "po",
        "xlf" | "xliff" => "xliff",
        "json" if name == "catalog.json" || f.parent().is_some_and(catalog::is_project) => "catalog",
        "json" => {
            let v = read_json(f)?;
            if name == "messages.json" && v.as_object().is_some_and(|m| m.values().any(|x| x.get("message").is_some())) {
                "chrome"
            } else if v.as_object().is_some_and(|m| m.keys().any(|k| k.starts_with('@'))) {
                "arb"
            } else if records::find(&v).is_some() {
                "records"
            } else if v.is_object() {
                "json"
            } else {
                return Err(format!("{}: no texts found in this JSON", f.display()));
            }
        }
        _ => return Err(format!("{}: this kind of file is not supported yet", f.display())),
    })
}

/// The file that best stands for a folder: catalog.json, a file named after a language, a locale folder, or any supported file.
fn representative(dir: &Path) -> Option<PathBuf> {
    if catalog::is_project(dir) {
        return Some(dir.join("catalog.json"));
    }
    let list = |d: &Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        v.sort();
        v
    };
    let supported = |f: &PathBuf| f.is_file() && FILE_TYPES.contains(&ext_of(f).as_str()) && ext_of(f) != "langloc";
    let files = list(dir);
    if let Some(f) = files.iter().find(|f| supported(f) && Layout::of(f, None).is_some()) {
        return Some(f.clone());
    }
    // _locales/fr/messages.json, locale/fr/LC_MESSAGES/game.po, or fr/ directly inside
    for base in [dir.to_path_buf(), dir.join("_locales"), dir.join("locale"), dir.join("locales")] {
        for sub in list(&base).into_iter().filter(|d| d.is_dir() && files::is_code(&d.file_name().unwrap_or_default().to_string_lossy())) {
            let inner = list(&sub).into_iter().chain(list(&sub.join("LC_MESSAGES")));
            if let Some(f) = inner.into_iter().find(|f| supported(f)) {
                return Some(f);
            }
        }
    }
    files.into_iter().find(|f| supported(f))
}

// ---------- shared by the formats with one file per language

/// The files picked for import: where they are, and the pattern for languages added later.
pub(crate) struct Files {
    pub dir: PathBuf,
    pub pattern: Option<String>,
    pub files: IndexMap<String, PathBuf>,
}

impl Files {
    /// `hint` is the language the opened file declares inside it. `with_source` is false when the original has no file (PO).
    pub fn pick(file: &Path, hint: Option<&str>, o: &Options, with_source: bool) -> Result<Files, String> {
        match Layout::of(file, hint) {
            Some((l, _)) => {
                let mut files = IndexMap::new();
                let wanted = with_source.then_some(&o.source).into_iter().chain(o.languages.iter());
                for c in wanted {
                    let p = l.path(c);
                    if !p.is_file() {
                        return Err(format!("{}: not found", p.display()));
                    }
                    files.insert(c.clone(), p);
                }
                Ok(Files { dir: l.dir, pattern: Some(l.pattern), files })
            }
            None => {
                let code = o.language.clone().or_else(|| hint.map(str::to_string)).unwrap_or_else(|| o.source.clone());
                Ok(Files { dir: file.parent().unwrap_or(Path::new(".")).into(), pattern: None, files: [(code, file.to_path_buf())].into() })
            }
        }
    }

    pub fn origin(&self, kind: &str) -> Value {
        let files: Map<String, Value> = self.files.iter().map(|(c, p)| (c.clone(), files::rel(&self.dir, p).into())).collect();
        serde_json::json!({ "format": kind, "path": self.dir, "pattern": self.pattern, "files": files })
    }
}

/// How a pack was imported, read back for export.
#[derive(Serialize, Deserialize, Default, Debug)]
pub(crate) struct Origin {
    pub format: String,
    pub path: PathBuf,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub files: IndexMap<String, String>,
    #[serde(default)]
    pub mapping: Option<Mapping>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Origin {
    pub fn of(p: &Pack) -> Result<Origin, String> {
        serde_json::from_value(p.origin.clone().ok_or("this project was not imported from game files")?).map_err(|e| e.to_string())
    }

    /// A file as it was imported, looked for in the original folder, then in `dir`.
    pub fn existing(&self, dir: &Path, rel: &str) -> Option<PathBuf> {
        [self.path.join(rel), dir.join(rel)].into_iter().find(|p| p.is_file())
    }

    /// The file a language had when imported.
    pub fn file_of(&self, dir: &Path, code: &str) -> Option<PathBuf> {
        self.existing(dir, self.files.get(code)?)
    }

    /// Where to write a language: its own file, or a new one following the others' naming.
    pub fn out(&self, dir: &Path, code: &str) -> PathBuf {
        match self.files.get(code) {
            Some(f) => dir.join(f),
            None => {
                let layout = self.pattern.as_ref().map(|p| Layout { dir: dir.into(), pattern: p.clone() });
                let first = self.files.values().next().map_or("texts.json", |s| s.as_str());
                files::new_file(layout.as_ref(), dir, first, code)
            }
        }
    }

    pub fn str(&self, k: &str) -> Option<&str> {
        self.extra.get(k).and_then(Value::as_str)
    }
}

/// The scan of a file in a one-file-per-language format. `valid` says whether a neighbour is really a texts file.
pub(crate) fn scan_languages(file: &Path, hint: Option<&str>, valid: impl Fn(&Path) -> bool) -> Scan {
    match Layout::of(file, hint) {
        Some((l, code)) => {
            let languages: Vec<String> = l.languages().into_iter().filter(|c| c == &code || valid(&l.path(c))).collect();
            let source = languages.iter().find(|c| c.split(['-', '_']).next() == Some("en")).cloned().unwrap_or(code.clone());
            Scan { languages, source: Some(source), language: Some(code), ..Default::default() }
        }
        None => Scan { language: hint.map(str::to_string), source: hint.map(str::to_string), ..Default::default() },
    }
}

/// Projects are named after the game: texts usually sit in a folder called lang, locales, i18n...
pub(crate) fn project_name(dir: &Path) -> String {
    let generic = ["lang", "langs", "language", "languages", "locale", "locales", "_locales", "l10n", "i18n", "translations", "texts", "textos", "strings", "localization", "data", "assets", "res", "resources", "src", "lc_messages", "values", "content"];
    let mut d = dir;
    while d.file_name().is_some_and(|n| generic.contains(&n.to_string_lossy().to_lowercase().as_str()) || files::is_code(&n.to_string_lossy())) {
        match d.parent() {
            Some(p) if p.file_name().is_some() => d = p,
            _ => break,
        }
    }
    d.file_name().map_or("Project".into(), |n| n.to_string_lossy().to_string())
}

/// Category from the key: "menu.play" → "menu".
pub(crate) fn category_of(key: &str) -> String {
    key.split_once('.').map(|x| x.0).unwrap_or("").into()
}

/// Adds the categories used by entries that the pack does not list yet.
pub(crate) fn fill_categories(p: &mut Pack) {
    for e in p.entries.values() {
        if !p.categories.iter().any(|c| c.id == e.category) {
            p.categories.push(Category { id: e.category.clone(), ..Default::default() });
        }
    }
}

/// Puts a text into an entry, creating the entry; non-original texts remember the original they came from.
pub(crate) fn put(p: &mut Pack, key: &str, code: &str, text: String, context: Option<String>) {
    let source = p.source_language.clone();
    let e = p.entries.entry(key.to_string()).or_insert_with(|| Entry { category: category_of(key), ..Default::default() });
    let (from, from_text) = if code == source { (None, None) } else { (Some(source.clone()), Some(e.texts.get(&source).map(|t| t.text.clone()).unwrap_or_default())) };
    e.texts.insert(code.to_string(), Text { text, context, from, from_text, ..Default::default() });
}

/// The text to export for a language: its own, or the original when it has none, so the game never shows an empty line.
pub(crate) fn text_or_source<'a>(p: &'a Pack, e: &'a Entry, code: &str) -> Option<&'a str> {
    e.texts.get(code).filter(|t| !t.text.is_empty()).or_else(|| e.texts.get(&p.source_language)).map(|t| t.text.as_str())
}

pub(crate) fn read_text(f: &Path) -> Result<String, String> {
    let s = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

pub(crate) fn read_json(f: &Path) -> Result<Value, String> {
    serde_json::from_str(&read_text(f)?).map_err(|e| format!("{}: {e}", f.display()))
}

/// Pretty JSON with a final newline, UTF-8 without BOM: the same bytes as JSON.stringify(x, null, 2) + "\n".
pub(crate) fn to_json<T: Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).expect("json") + "\n"
}

/// Writes next to the target and then renames, so a crash never leaves half a file.
pub fn write_atomic(f: &Path, s: &str) -> Result<(), String> {
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let tmp = f.with_extension("tmp~");
    std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, f)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", f.display())
    })
}

#[cfg(test)]
pub(crate) fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("langloc-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_read_through_the_right_file() {
        let d = temp_dir("rep");
        std::fs::create_dir_all(d.join("_locales/fr")).unwrap();
        std::fs::write(d.join("_locales/fr/messages.json"), r#"{"hi":{"message":"Salut"}}"#).unwrap();
        std::fs::write(d.join("settings.json"), r#"{"volume":"high"}"#).unwrap();
        let s = scan(&d).unwrap();
        assert_eq!((s.kind.as_str(), s.language.as_deref()), ("chrome", Some("fr")));
        assert_eq!(scan(&temp_dir("rep-empty")).unwrap().kind, "none");
    }

    #[test]
    fn project_names_skip_generic_folders() {
        assert_eq!(project_name(Path::new("C:/Games/Moon Garden/assets/lang")), "Moon Garden");
        assert_eq!(project_name(Path::new("C:/Games/Moon Garden/_locales/fr")), "Moon Garden");
    }
}
