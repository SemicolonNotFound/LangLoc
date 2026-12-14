//! Browser extension texts: _locales/<lang>/messages.json, each text {"message": "...", "description": "...", "placeholders": {...}}.
//! The description is the context; placeholders ($name$) go to every language, since each file needs them.

use crate::{read_json, to_json, write_atomic, Files, Options, Origin, Pack, Scan};
use serde_json::{Map, Value};
use std::path::Path;

fn is_messages(f: &Path) -> bool {
    read_json(f).is_ok_and(|v| v.as_object().is_some_and(|m| m.values().any(|x| x.get("message").is_some())))
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    Ok(crate::scan_languages(file, None, is_messages))
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let f = Files::pick(file, None, o, true)?;
    let source = if f.pattern.is_some() { o.source.clone() } else { f.files.keys().next().cloned().unwrap_or_default() };
    let mut p = Pack::new(&crate::project_name(&f.dir), &source);
    p.origin = Some(f.origin("chrome"));
    let mut files: Vec<_> = f.files.iter().collect();
    files.sort_by_key(|(c, _)| **c != source);
    for (code, path) in files {
        let Value::Object(m) = read_json(path)? else { return Err(format!("{}: not a messages.json", path.display())) };
        for (k, v) in &m {
            let Some(text) = v.get("message").and_then(Value::as_str) else { continue };
            let desc = v.get("description").and_then(Value::as_str).map(str::to_string);
            crate::put(&mut p, k, code, text.into(), desc);
            let e = p.entries.get_mut(k).unwrap();
            e.category = String::new();
            if let Some(ph) = v.get("placeholders").and_then(Value::as_object).filter(|_| *code == source) {
                let ex: Map<String, Value> = ph.iter().map(|(n, d)| (n.clone(), d.get("example").cloned().unwrap_or(Value::from("")))).collect();
                e.vars = Some(Value::Object(ex));
                e.extra.insert("placeholders".into(), Value::Object(ph.clone()));
            }
        }
        p.languages.insert(code.clone(), Default::default());
    }
    crate::fill_categories(&mut p);
    Ok(p)
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    for code in p.languages.keys() {
        let mut out = Map::new();
        for (k, e) in &p.entries {
            let Some(text) = crate::text_or_source(p, e, code) else { continue };
            let mut m = Map::new();
            m.insert("message".into(), text.into());
            if let Some(d) = e.texts.get(code).and_then(|t| t.context.clone()).filter(|c| !c.is_empty()) {
                m.insert("description".into(), d.into());
            }
            if let Some(ph) = e.extra.get("placeholders") {
                m.insert("placeholders".into(), ph.clone());
            }
            out.insert(k.clone(), Value::Object(m));
        }
        write_atomic(&o.out(dir, code), &to_json(&out))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_gets_its_folder_and_the_placeholders() {
        let d = crate::temp_dir("chrome");
        let en = d.join("_locales/en");
        std::fs::create_dir_all(&en).unwrap();
        std::fs::write(
            en.join("messages.json"),
            r#"{"hi":{"message":"Hi $user$","description":"Popup title","placeholders":{"user":{"content":"$1","example":"Ana"}}}}"#,
        )
        .unwrap();
        let s = crate::scan(&d).unwrap();
        assert_eq!((s.kind.as_str(), s.language.as_deref()), ("chrome", Some("en")));
        let mut p = crate::import(&s.file, &Options { source: "en".into(), ..Default::default() }).unwrap();
        assert_eq!(p.entries["hi"].texts["en"].context.as_deref(), Some("Popup title"));
        p.languages.insert("pt_BR".into(), Default::default());
        crate::put(&mut p, "hi", "pt_BR", "Oi $user$".into(), None);
        crate::export(&p, &d.join("_locales")).unwrap();
        let pt = read_json(&d.join("_locales/pt_BR/messages.json")).unwrap();
        assert_eq!(pt["hi"]["message"], "Oi $user$");
        assert_eq!(pt["hi"]["placeholders"]["user"]["content"], "$1");
    }
}
