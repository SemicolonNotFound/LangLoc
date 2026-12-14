//! JSON made of records: dialogue lists, item databases, one object per text with a field per language.
//!   [{"id": "intro_1", "speaker": "Mira", "en": "Hello!", "fr": "Salut !"}]
//!   {"intro_1": {"en": "Hello!", "fr": "Salut !", "note": "first line"}}
//!   {"dialogues": [{"id": "a", "text": "Hello!"}]}         (the dev says "text" is English)
//! Export writes the texts back into the same file, leaving every other field alone.

use crate::csv::{guess, source_guess};
use crate::files::is_code;
use crate::{read_json, to_json, write_atomic, Mapping, Options, Origin, Pack, Scan};
use serde_json::{Map, Value};
use std::path::Path;

/// Records directly here: an array of objects, or an object of objects keyed by language codes.
fn here(v: &Value) -> bool {
    match v {
        Value::Array(a) => !a.is_empty() && a.iter().all(Value::is_object),
        // {"menu": {"play": "Play"}} is nested key-value, not records: the inner keys must be languages
        Value::Object(m) => !m.is_empty() && m.values().all(|x| x.as_object().is_some_and(|o| o.keys().any(|k| is_code(k)))),
        _ => false,
    }
}

/// Where the records are: "" for the whole file, or the name of the field holding them.
pub fn find(v: &Value) -> Option<String> {
    if here(v) {
        return Some(String::new());
    }
    let m = v.as_object()?;
    m.iter().filter(|(_, x)| x.is_array() && here(x)).max_by_key(|(_, x)| x.as_array().map_or(0, Vec::len)).map(|(k, _)| k.clone())
}

fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() { Some(v) } else { v.get(path) }
}

fn at_mut<'a>(v: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    if path.is_empty() { Some(v) } else { v.get_mut(path) }
}

/// Each record with its key: the object's own key, or the key field, or its position.
fn each<'a>(v: &'a Value, key: &str) -> Vec<(String, &'a Map<String, Value>)> {
    match v {
        Value::Object(m) => m.iter().filter_map(|(k, x)| Some((k.clone(), x.as_object()?))).collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                let o = x.as_object()?;
                let k = o.get(key).map(|k| k.as_str().map(str::to_string).unwrap_or_else(|| k.to_string())).unwrap_or_else(|| i.to_string());
                Some((k, o))
            })
            .collect(),
        _ => vec![],
    }
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    let v = read_json(file)?;
    let path = find(&v).ok_or_else(|| format!("{}: no records found", file.display()))?;
    let recs = at(&v, &path).unwrap();
    let mut fields: Vec<String> = vec![];
    for (_, o) in each(recs, "").iter().take(200) {
        for (k, x) in o.iter() {
            if (x.is_string() || x.is_number()) && !fields.contains(k) {
                fields.push(k.clone());
            }
        }
    }
    let mut m = guess(&fields, recs.is_object());
    m.records = path;
    Ok(Scan { languages: m.langs.values().cloned().collect(), source: source_guess(&m), fields, mapping: Some(m), ..Default::default() })
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let m: Mapping = o.mapping.clone().ok_or("choose what each field is")?;
    if !m.langs.values().any(|c| *c == o.source) {
        return Err(format!("no field is marked as {}, the original language", o.source));
    }
    let v = read_json(file)?;
    let recs = at(&v, &m.records).ok_or("the records were not found")?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let mut p = Pack::new(&crate::project_name(dir), &o.source);
    let mut langs: Vec<_> = m.langs.iter().collect();
    langs.sort_by_key(|(_, c)| **c != o.source);
    for (k, rec) in each(recs, &m.key) {
        let ctx = m.context.as_ref().and_then(|c| rec.get(c)).and_then(Value::as_str).map(str::to_string);
        for (field, code) in &langs {
            let text = rec.get(*field).and_then(Value::as_str).unwrap_or_default().to_string();
            if **code == o.source || !text.is_empty() {
                crate::put(&mut p, &k, code, text, if **code == o.source { ctx.clone() } else { None });
            }
        }
        if let Some(e) = p.entries.get_mut(&k) {
            e.category = String::new();
        }
    }
    for c in m.langs.values() {
        p.languages.insert(c.clone(), Default::default());
    }
    crate::fill_categories(&mut p);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    p.origin = Some(serde_json::json!({ "format": "records", "path": dir, "file": name, "mapping": m }));
    Ok(p)
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    let m = o.mapping.clone().unwrap_or_default();
    let file = o.str("file").unwrap_or("texts.json").to_string();
    let mut v = read_json(&o.existing(dir, &file).ok_or("the original file was not found, the texts are written into it")?)?;
    // languages added in the app get a field named after their code
    let mut field_of: Vec<(String, String)> = m.langs.iter().map(|(f, c)| (f.clone(), c.clone())).collect();
    for c in p.languages.keys() {
        if !field_of.iter().any(|(_, x)| x == c) {
            field_of.push((c.clone(), c.clone()));
        }
    }
    let recs = at_mut(&mut v, &m.records).ok_or("the records were not found")?;
    let keys: Vec<String> = each(recs, &m.key).into_iter().map(|(k, _)| k).collect();
    let objs: Vec<&mut Map<String, Value>> = match recs {
        Value::Object(mm) => mm.values_mut().filter_map(Value::as_object_mut).collect(),
        Value::Array(a) => a.iter_mut().filter_map(Value::as_object_mut).collect(),
        _ => vec![],
    };
    for (k, rec) in keys.iter().zip(objs) {
        let Some(e) = p.entries.get(k) else { continue };
        for (field, code) in &field_of {
            match e.texts.get(code).filter(|t| !t.text.is_empty()) {
                Some(t) => {
                    rec.insert(field.clone(), t.text.clone().into());
                }
                None if rec.contains_key(field) => {}
                None => {} // not translated: the field is not added, the game falls back as it already does
            }
        }
        if let (Some(c), Some(ctx)) = (&m.context, e.texts.get(&p.source_language).and_then(|t| t.context.clone())) {
            rec.insert(c.clone(), ctx.into());
        }
    }
    write_atomic(&dir.join(&file), &to_json(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialogue_list_with_one_language() {
        let d = crate::temp_dir("rec");
        let src = r#"{"version":3,"dialogues":[{"id":"a","speaker":"Mira","text":"Hello!","mood":2},{"id":"b","speaker":"Fox","text":"Run!"}]}"#;
        std::fs::write(d.join("story.json"), src).unwrap();
        let s = crate::scan(&d.join("story.json")).unwrap();
        assert_eq!(s.kind, "records");
        let mut m = s.mapping.unwrap();
        assert_eq!((m.records.as_str(), m.key.as_str()), ("dialogues", "id"));
        assert!(m.langs.is_empty(), "\"text\" is not a language: the user says which one it is");
        m.langs.insert("text".into(), "en".into());
        m.context = Some("speaker".into());

        let mut p = crate::import(&s.file, &Options { source: "en".into(), mapping: Some(m), ..Default::default() }).unwrap();
        assert_eq!(p.entries["a"].texts["en"].context.as_deref(), Some("Mira"));
        p.languages.insert("fr".into(), Default::default());
        crate::put(&mut p, "a", "fr", "Salut !".into(), None);
        crate::export(&p, &d).unwrap();
        let v = read_json(&d.join("story.json")).unwrap();
        assert_eq!(v["dialogues"][0], serde_json::json!({"id":"a","speaker":"Mira","text":"Hello!","mood":2,"fr":"Salut !"}));
        assert_eq!(v["version"], 3);
        assert!(v["dialogues"][1].get("fr").is_none());
    }

    #[test]
    fn keyed_by_object_with_language_fields() {
        let d = crate::temp_dir("rec2");
        std::fs::write(d.join("t.json"), r#"{"play":{"en":"Play","de":"Spielen","note":"button"},"quit":{"en":"Quit"}}"#).unwrap();
        let s = crate::scan(&d.join("t.json")).unwrap();
        let m = s.mapping.clone().unwrap();
        assert_eq!((m.key.as_str(), m.context.as_deref()), ("", Some("note")));
        assert_eq!(s.languages, ["en", "de"]);
        let p = crate::import(&s.file, &Options { source: "en".into(), mapping: Some(m), ..Default::default() }).unwrap();
        assert_eq!(p.entries["play"].texts["de"].text, "Spielen");
        assert_eq!(p.entries.len(), 2);
    }

    #[test]
    fn nested_key_value_is_not_records() {
        assert_eq!(find(&serde_json::json!({"menu": {"play": "Play"}})), None);
    }
}
