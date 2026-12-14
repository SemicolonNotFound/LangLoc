//! ARB, Flutter's format: app_en.arb, app_pt_BR.arb. Flat JSON with "@key" notes next to each text:
//! {"@@locale": "en", "hello": "Hello {name}", "@hello": {"description": "Greeting", "placeholders": {"name": {"example": "Ana"}}}}
//! The description is the context. The notes live in the original language's file only, as Flutter expects.

use crate::{read_json, to_json, write_atomic, Files, Options, Origin, Pack, Scan};
use serde_json::{Map, Value};
use std::path::Path;

fn locale(v: &Value) -> Option<String> {
    v.get("@@locale").and_then(Value::as_str).map(str::to_string)
}

fn is_arb(f: &Path) -> bool {
    read_json(f).is_ok_and(|v| v.is_object())
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    let v = read_json(file)?;
    Ok(crate::scan_languages(file, locale(&v).as_deref(), is_arb))
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let hint = locale(&read_json(file)?);
    let f = Files::pick(file, hint.as_deref(), o, true)?;
    let source = if f.pattern.is_some() { o.source.clone() } else { f.files.keys().next().cloned().unwrap_or_default() };
    let mut p = Pack::new(&crate::project_name(&f.dir), &source);
    p.origin = Some(f.origin("arb"));
    // the original first, so its notes and key order come first
    let mut files: Vec<_> = f.files.iter().collect();
    files.sort_by_key(|(c, _)| **c != source);
    for (code, path) in files {
        let Value::Object(m) = read_json(path)? else { return Err(format!("{}: not an ARB file", path.display())) };
        for (k, v) in &m {
            let Some(text) = v.as_str().filter(|_| !k.starts_with('@')) else { continue };
            let note = m.get(&format!("@{k}"));
            let context = note.and_then(|n| n.get("description")).and_then(Value::as_str).map(str::to_string);
            crate::put(&mut p, k, code, text.into(), if *code == source { context } else { None });
            let e = p.entries.get_mut(k).unwrap();
            e.category = String::new();
            if let (true, Some(n)) = (*code == source, note) {
                if let Some(ph) = n.get("placeholders").and_then(Value::as_object) {
                    let ex: Map<String, Value> = ph.iter().map(|(name, d)| (name.clone(), d.get("example").cloned().unwrap_or(Value::from("")))).collect();
                    e.vars = Some(Value::Object(ex));
                }
                e.extra.insert("arb".into(), n.clone());
            }
        }
        p.languages.insert(code.clone(), Default::default());
    }
    crate::fill_categories(&mut p);
    Ok(p)
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    let src = o.file_of(dir, &p.source_language).ok_or("the original language file was not found")?;
    let Value::Object(template) = read_json(&src)? else { return Err("the original ARB file is not an object".into()) };
    for code in p.languages.keys() {
        let own = o.file_of(dir, code).and_then(|f| read_json(&f).ok());
        let mut out = Map::new();
        // file notes (@@locale, @@last_modified...) from this language's own file, or the original's with its locale
        for (k, v) in own.as_ref().and_then(Value::as_object).unwrap_or(&template) {
            if k.starts_with("@@") {
                out.insert(k.clone(), v.clone());
            }
        }
        if template.contains_key("@@locale") || out.contains_key("@@locale") {
            out.insert("@@locale".into(), code.clone().into());
        }
        for (k, v) in &template {
            if k.starts_with('@') || !v.is_string() {
                continue;
            }
            let Some(e) = p.entries.get(k) else { continue };
            out.insert(k.clone(), crate::text_or_source(p, e, code).unwrap_or_default().into());
            if *code == p.source_language {
                let mut note = e.extra.get("arb").cloned().unwrap_or_else(|| Value::Object(Map::new()));
                let ctx = e.texts.get(code).and_then(|t| t.context.clone()).filter(|c| !c.is_empty());
                match (ctx, note.as_object_mut()) {
                    (Some(c), Some(n)) => {
                        n.insert("description".into(), c.into());
                    }
                    (None, Some(n)) => {
                        n.remove("description");
                    }
                    _ => {}
                }
                if note.as_object().is_some_and(|n| !n.is_empty()) {
                    out.insert(format!("@{k}"), note);
                }
            }
        }
        write_atomic(&o.out(dir, code), &to_json(&out))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_become_context_and_go_back_to_the_original_only() {
        let d = crate::temp_dir("arb");
        std::fs::write(
            d.join("app_en.arb"),
            r#"{"@@locale":"en","hello":"Hello {name}","@hello":{"description":"Greeting on the title screen","placeholders":{"name":{"example":"Ana"}}},"bye":"Bye"}"#,
        )
        .unwrap();
        std::fs::write(d.join("app_pt_BR.arb"), r#"{"@@locale":"pt_BR","hello":"Olá {name}"}"#).unwrap();
        let s = crate::scan(&d.join("app_pt_BR.arb")).unwrap();
        assert_eq!((s.kind.as_str(), s.languages.clone(), s.source.as_deref()), ("arb", vec!["en".to_string(), "pt_BR".to_string()], Some("en")));

        let mut p = crate::import(&s.file, &Options { source: "en".into(), languages: vec!["pt_BR".into()], ..Default::default() }).unwrap();
        let hello = &p.entries["hello"];
        assert_eq!(hello.texts["en"].context.as_deref(), Some("Greeting on the title screen"));
        assert_eq!(hello.vars, Some(serde_json::json!({"name": "Ana"})));
        p.languages.insert("fr".into(), Default::default());
        crate::put(&mut p, "bye", "fr", "Salut".into(), None);

        crate::export(&p, &d).unwrap();
        assert_eq!(read_json(&d.join("app_fr.arb")).unwrap(), serde_json::json!({"@@locale":"fr","hello":"Hello {name}","bye":"Salut"}));
        let en = read_json(&d.join("app_en.arb")).unwrap();
        assert_eq!(en["@hello"]["placeholders"]["name"]["example"], "Ana");
        assert_eq!(read_json(&d.join("app_pt_BR.arb")).unwrap()["@@locale"], "pt_BR");
    }
}
