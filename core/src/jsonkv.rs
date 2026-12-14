//! Key-value JSON, one file per language: en.json, lang/pt-BR.json, strings.fr.json...
//! Flat ({"menu.play": "Play"}) or nested ({"menu": {"play": "Play"}}), arrays of lines included.
//! Nested keys become "menu.play"; the first part becomes the category.

use crate::{read_json, to_json, write_atomic, Files, Options, Origin, Pack, Scan};
use indexmap::IndexMap;
use serde_json::Value;
use std::path::Path;

pub fn flatten(v: &Value) -> IndexMap<String, String> {
    fn walk(v: &Value, key: String, out: &mut IndexMap<String, String>) {
        let join = |k: &str| if key.is_empty() { k.to_string() } else { format!("{key}.{k}") };
        match v {
            Value::String(s) => {
                out.insert(key, s.clone());
            }
            Value::Object(m) => m.iter().for_each(|(k, x)| walk(x, join(k), out)),
            Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| walk(x, join(&i.to_string()), out)),
            _ => {} // numbers and booleans are not text: left as they are
        }
    }
    let mut out = IndexMap::new();
    walk(v, String::new(), &mut out);
    out
}

/// Replaces every text in `v` for which `get` has one, keeping the structure and everything else.
fn fill(v: &mut Value, key: String, get: &dyn Fn(&str) -> Option<String>) {
    let join = |k: &str| if key.is_empty() { k.to_string() } else { format!("{key}.{k}") };
    match v {
        Value::String(s) => {
            if let Some(t) = get(&key) {
                *s = t;
            }
        }
        Value::Object(m) => m.iter_mut().for_each(|(k, x)| fill(x, join(k), get)),
        Value::Array(a) => a.iter_mut().enumerate().for_each(|(i, x)| fill(x, join(&i.to_string()), get)),
        _ => {}
    }
}

fn is_texts(f: &Path) -> bool {
    read_json(f).is_ok_and(|v| v.is_object() && !flatten(&v).is_empty())
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    if !is_texts(file) {
        return Err(format!("{}: no texts found in this JSON", file.display()));
    }
    Ok(crate::scan_languages(file, None, is_texts))
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let f = Files::pick(file, None, o, true)?;
    let source = if f.pattern.is_some() { o.source.clone() } else { f.files.keys().next().cloned().unwrap_or_default() };
    let mut p = Pack::new(&crate::project_name(&f.dir), &source);
    p.origin = Some(f.origin("json"));
    for (code, path) in &f.files {
        let v = read_json(path)?;
        for (k, t) in flatten(&v) {
            crate::put(&mut p, &k, code, t, None);
        }
        p.languages.insert(code.clone(), Default::default());
    }
    crate::fill_categories(&mut p);
    Ok(p)
}

/// Writes every language shaped like the original language's file.
/// A text not translated yet keeps the original text, so the game never shows an empty line.
pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    let src = o.file_of(dir, &p.source_language).ok_or("the original language file was not found, it shapes the other files")?;
    let template = read_json(&src)?;
    for code in p.languages.keys() {
        let mut v = template.clone();
        let get = |k: &str| p.entries.get(k).and_then(|e| crate::text_or_source(p, e, code)).map(str::to_string);
        fill(&mut v, String::new(), &get);
        // shortcut: always 2-space indentation and only the original file's keys; keep the file's own indentation and new keys if devs ask
        write_atomic(&o.out(dir, code), &to_json(&v))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Text;

    #[test]
    fn nested_import_and_export_keep_the_shape() {
        let d = crate::temp_dir("kv");
        std::fs::write(d.join("en.json"), r#"{"menu":{"play":"Play","quit":"Quit"},"intro":["Hello","Bye"],"speed":1.5,"hud.coins":"{n} coins"}"#).unwrap();
        std::fs::write(d.join("de.json"), r#"{"menu":{"play":"Spielen"},"old":"Alt"}"#).unwrap();
        std::fs::write(d.join("broken.json"), "{ nope").unwrap();
        let s = crate::scan(&d).unwrap();
        assert_eq!((s.kind.as_str(), s.languages.clone(), s.source.as_deref()), ("json", vec!["de".to_string(), "en".to_string()], Some("en")));

        let mut p = crate::import(&s.file, &Options { source: "en".into(), languages: vec!["de".into()], ..Default::default() }).unwrap();
        assert_eq!(p.entries.keys().collect::<Vec<_>>(), ["menu.play", "menu.quit", "intro.0", "intro.1", "hud.coins", "old"]);
        assert_eq!(p.categories.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["menu", "intro", "hud", ""]);
        let play = &p.entries["menu.play"].texts["de"];
        assert_eq!((play.from.as_deref(), play.from_text.as_deref()), (Some("en"), Some("Play")));

        p.entries.get_mut("intro.1").unwrap().texts.insert("de".into(), Text { text: "Tschüss".into(), ..Default::default() });
        p.languages.insert("fr".into(), Default::default());
        let out = crate::temp_dir("kv-out");
        crate::export(&p, &out).unwrap();
        let de = read_json(&out.join("de.json")).unwrap();
        assert_eq!(de, serde_json::json!({"menu":{"play":"Spielen","quit":"Quit"},"intro":["Hello","Tschüss"],"speed":1.5,"hud.coins":"{n} coins"}));
        assert_eq!(read_json(&out.join("en.json")).unwrap(), read_json(&d.join("en.json")).unwrap());
        assert!(out.join("fr.json").is_file(), "a language added in the app gets a file named like the others");
    }

    #[test]
    fn a_lone_file_without_a_language_in_its_name() {
        let d = crate::temp_dir("kv-lone");
        std::fs::write(d.join("texts.json"), r#"{"a":"Olá"}"#).unwrap();
        let s = crate::scan(&d.join("texts.json")).unwrap();
        assert_eq!((s.language.clone(), s.languages.len()), (None, 0), "the app asks which language it is");
        let mut p = crate::import(&s.file, &Options { source: "pt-BR".into(), ..Default::default() }).unwrap();
        assert_eq!(p.source_language, "pt-BR");
        p.languages.insert("en".into(), Default::default());
        crate::put(&mut p, "a", "en", "Hello".into(), None);
        crate::export(&p, &d).unwrap();
        assert_eq!(read_json(&d.join("texts.en.json")).unwrap(), serde_json::json!({"a":"Hello"}));
        assert_eq!(read_json(&d.join("texts.json")).unwrap(), serde_json::json!({"a":"Olá"}));
    }

    #[test]
    fn missing_source_is_refused() {
        let d = crate::temp_dir("kv2");
        std::fs::write(d.join("en.json"), r#"{"a":"A"}"#).unwrap();
        assert!(crate::import(&d.join("en.json"), &Options { source: "fr".into(), ..Default::default() }).unwrap_err().contains("fr.json"));
    }
}
