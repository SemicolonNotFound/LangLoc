use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const FORMAT: &str = "langloc/1";
pub const EXT: &str = "langloc";

// Every struct keeps the fields it does not know in `extra`, so a pack written by a newer app survives an older one.

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Pack {
    pub format: String,
    pub project: Project,
    pub version: String,
    #[serde(default)]
    pub purpose: Purpose,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    pub source_language: String,
    #[serde(default)]
    pub languages: IndexMap<String, Language>,
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub entries: IndexMap<String, Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    #[default]
    Project,
    Translation,
    Review,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Language {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Language this one is usually translated from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<Value>,
    /// Category names shown to people working in this language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<IndexMap<String, String>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Category {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Hidden from translators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Entry {
    #[serde(default)]
    pub category: String,
    /// Most characters that fit on screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    /// Placeholders such as {n}, with an example value: {"n": "3"}. Kept as any JSON because old files have "" here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vars: Option<Value>,
    #[serde(default)]
    pub texts: IndexMap<String, Text>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Text {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Language this text was translated from, and that text at the time, to flag when the original changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_context: Option<String>,
    /// Who wrote it, for the credits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Changes proposed by reviewers, waiting for the developer to accept or reject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestions: Option<Vec<Suggestion>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Suggestion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Pack {
    pub fn new(name: &str, source_language: &str) -> Pack {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        Pack {
            format: FORMAT.into(),
            // shortcut: time + pid is unique enough to tell projects apart, switch to a real UUID if packs ever get merged across many machines automatically
            project: Project { id: format!("{nanos:x}-{:x}", std::process::id()), name: name.into(), extra: Map::new() },
            version: "0.1.0".into(),
            source_language: source_language.into(),
            ..Default::default()
        }
    }

    pub fn load(f: &Path) -> Result<Pack, String> {
        let v = crate::read_json(f)?;
        let format = v.get("format").and_then(|x| x.as_str()).unwrap_or("");
        let major = format.strip_prefix("langloc/").and_then(|m| m.split('.').next()?.parse::<u32>().ok());
        match major {
            None => return Err(format!("{}: not a .{EXT} file", f.display())),
            Some(m) if m > 1 => return Err(format!("{}: made by a newer version of the app, please update", f.display())),
            _ => {}
        }
        serde_json::from_value(v).map_err(|e| format!("{}: {e}", f.display()))
    }

    /// The part of the project someone else works on: some languages, some categories (empty = all),
    /// without internal categories or the paths of the developer's computer.
    pub fn subset(&self, languages: &[String], categories: &[String]) -> Pack {
        let internal: Vec<&str> = self.categories.iter().filter(|c| c.internal == Some(true)).map(|c| c.id.as_str()).collect();
        let keep_cat = |c: &str| !internal.contains(&c) && (categories.is_empty() || categories.iter().any(|x| x == c));
        let mut p = self.clone();
        p.origin = None;
        p.languages.retain(|c, _| languages.contains(c));
        p.categories.retain(|c| keep_cat(&c.id));
        p.entries.retain(|_, e| keep_cat(&e.category));
        for e in p.entries.values_mut() {
            e.texts.retain(|c, _| languages.contains(c));
        }
        p
    }

    /// Keeps a copy of a published version in the history folder: <name>.history/v0.1.1.langloc
    pub fn keep_version(&self, f: &Path) -> Result<(), String> {
        crate::write_atomic(&history_dir(f).join(format!("v{}.{EXT}", self.version)), &crate::to_json(self))
    }

    /// Saves, first copying the old file to the history folder at most every 10 minutes.
    pub fn save(&self, f: &Path) -> Result<(), String> {
        if f.exists() {
            snapshot(f, Duration::from_secs(600), 30)?;
        }
        crate::write_atomic(f, &crate::to_json(self))
    }
}

pub fn history_dir(f: &Path) -> PathBuf {
    let stem = f.file_stem().unwrap_or_default().to_string_lossy();
    f.with_file_name(format!("{stem}.history"))
}

fn snapshot(f: &Path, every: Duration, keep: usize) -> Result<(), String> {
    let d = history_dir(f);
    let mut old: Vec<PathBuf> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    old.sort();
    let newest = old.last().and_then(|p| p.metadata().ok()?.modified().ok());
    if newest.is_some_and(|t| t.elapsed().unwrap_or_default() < every) {
        return Ok(());
    }
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    std::fs::copy(f, d.join(format!("{secs}.{EXT}"))).map_err(|e| e.to_string())?;
    old.push(d.join("new"));
    for p in old.iter().take(old.len().saturating_sub(keep)) {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_fields_survive_a_round_trip() {
        let s = r#"{"format":"langloc/1.3","project":{"id":"x","name":"G","color":"red"},"version":"0.1.0","source_language":"en",
            "entries":{"a":{"category":"ui","texts":{"en":{"text":"Hi","tone":"warm"}},"audio":"a.ogg"}},"future":[1,2]}"#;
        let p: Pack = serde_json::from_str(s).unwrap();
        let back: Value = serde_json::to_value(&p).unwrap();
        assert_eq!(back["project"]["color"], "red");
        assert_eq!(back["entries"]["a"]["texts"]["en"]["tone"], "warm");
        assert_eq!(back["entries"]["a"]["audio"], "a.ogg");
        assert_eq!(back["future"], serde_json::json!([1, 2]));
    }

    #[test]
    fn the_apps_own_interface_texts_are_a_valid_pack() {
        let p = Pack::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/i18n/ui.langloc")).unwrap();
        let missing: Vec<_> = p.entries.iter().filter(|(_, e)| e.texts.get("en").map_or(true, |t| t.text.is_empty())).map(|(k, _)| k).collect();
        assert!(missing.is_empty(), "interface texts without English: {missing:?}");
    }

    #[test]
    fn subset_keeps_only_what_the_translator_needs() {
        let mut p = Pack::new("G", "en");
        p.origin = Some(serde_json::json!({"path": "C:/secret"}));
        p.categories = vec![Category { id: "ui".into(), ..Default::default() }, Category { id: "dev".into(), internal: Some(true), ..Default::default() }, Category { id: "story".into(), ..Default::default() }];
        for (k, c) in [("a", "ui"), ("b", "dev"), ("c", "story")] {
            let texts = [("en", "x"), ("fr", "y"), ("de", "z")].map(|(l, t)| (l.to_string(), Text { text: t.into(), ..Default::default() })).into();
            p.entries.insert(k.into(), Entry { category: c.into(), texts, ..Default::default() });
        }
        for l in ["en", "fr", "de"] {
            p.languages.insert(l.into(), Language::default());
        }
        let s = p.subset(&["en".into(), "fr".into()], &[]);
        assert_eq!(s.origin, None);
        assert_eq!(s.entries.keys().collect::<Vec<_>>(), ["a", "c"], "internal category left out");
        assert_eq!(s.entries["a"].texts.keys().collect::<Vec<_>>(), ["en", "fr"]);
        assert_eq!(s.languages.keys().collect::<Vec<_>>(), ["en", "fr"]);
        assert_eq!(p.subset(&["en".into()], &["story".into()]).entries.keys().collect::<Vec<_>>(), ["c"]);
    }

    #[test]
    fn save_load_and_refuse_newer_format() {
        let d = crate::temp_dir("pack");
        let f = d.join("g.langloc");
        let mut p = Pack::new("G", "en");
        p.entries.insert("a".into(), Entry { texts: [("en".to_string(), Text { text: "Hi".into(), ..Default::default() })].into(), ..Default::default() });
        p.save(&f).unwrap();
        p.save(&f).unwrap();
        assert_eq!(Pack::load(&f).unwrap(), p);
        assert_eq!(std::fs::read_dir(history_dir(&f)).unwrap().count(), 1, "second save is within 10 minutes: one snapshot");
        std::fs::write(&f, r#"{"format":"langloc/2"}"#).unwrap();
        assert!(Pack::load(&f).unwrap_err().contains("newer"));
        std::fs::write(&f, r#"{"a":1}"#).unwrap();
        assert!(Pack::load(&f).is_err());
    }
}
