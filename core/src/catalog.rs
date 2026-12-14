//! A folder with catalog.json (keys, categories, limits) and one <language>.json per language.
//! Export writes the files back in the same layout, byte for byte, so the game keeps reading them.

use crate::{read_json, to_json, write_atomic, Category, Entry, Language, Pack, Scan, Text};
use serde_json::{Map, Value};
use std::path::Path;

const CATALOG: &str = "catalog.json";
/// Language file entries whose key is not in the catalog. Kept so nothing is lost.
const ORPHANS: &str = "_orphan_entries";

pub fn is_project(dir: &Path) -> bool {
    dir.join(CATALOG).is_file()
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    let p = import(if file.is_dir() { file } else { file.parent().unwrap_or(file) })?;
    Ok(Scan { languages: p.languages.keys().cloned().collect(), source: Some(p.source_language), ..Default::default() })
}

pub fn import(dir: &Path) -> Result<Pack, String> {
    let cat = read_json(&dir.join(CATALOG))?;
    let bad = |m: &str| format!("{CATALOG}: {m}");
    if cat.get("format").and_then(Value::as_f64).unwrap_or(1.0) > 1.0 {
        return Err(bad("newer format, please update the app"));
    }
    let source = cat.get("source").and_then(Value::as_str).ok_or_else(|| bad("\"source\" missing"))?;
    let cats = cat.get("categories").and_then(Value::as_array).ok_or_else(|| bad("\"categories\" missing"))?;
    let entries = cat.get("entries").and_then(Value::as_object).ok_or_else(|| bad("\"entries\" missing"))?;

    // the texts usually live in <game>/textos: name the project after the game
    let named = if dir.file_name().is_some_and(|n| n == "textos") { dir.parent().unwrap_or(dir) } else { dir };
    let mut p = Pack::new(&named.file_name().unwrap_or_default().to_string_lossy(), source);
    p.origin = Some(serde_json::json!({ "format": "catalog", "path": dir }));
    p.categories = cats.iter().map(|c| serde_json::from_value::<Category>(c.clone())).collect::<Result<_, _>>().map_err(|e| bad(&e.to_string()))?;
    for (k, e) in entries {
        let e: Entry = serde_json::from_value(e.clone()).map_err(|x| bad(&format!("{k}: {x}")))?;
        p.entries.insert(k.clone(), e);
    }

    let mut files: Vec<_> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
    files.sort();
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
        if !name.to_lowercase().ends_with(".json") || name.eq_ignore_ascii_case(CATALOG) {
            continue;
        }
        let Value::Object(mut root) = read_json(&f)? else { continue };
        if !root.get("language").is_some_and(Value::is_string) {
            continue;
        }
        let code = name[..name.len() - 5].to_string();
        let items = match root.remove("entries") {
            Some(Value::Object(m)) => m,
            None => Map::new(),
            Some(_) => return Err(format!("{name}: \"entries\" is not an object")),
        };
        root.remove("format");
        root.remove("language");
        let mut lang: Language = serde_json::from_value(Value::Object(root)).map_err(|e| format!("{name}: {e}"))?;
        let mut orphans = Map::new();
        for (k, v) in items {
            let Value::Object(mut o) = v else { continue };
            let mut take = |f: &str| o.remove(f).and_then(|x| x.as_str().map(str::to_string));
            let t = Text {
                text: take("text").unwrap_or_default(),
                context: take("context"),
                from: take("from_language"),
                from_text: take("from_text"),
                from_context: take("from_context"),
                by: take("by"),
                suggestions: None,
                extra: o,
            };
            match p.entries.get_mut(&k) {
                Some(e) => {
                    e.texts.insert(code.clone(), t);
                }
                None => {
                    orphans.insert(k, Value::Object(old_text(&t)));
                }
            }
        }
        if !orphans.is_empty() {
            lang.extra.insert(ORPHANS.into(), Value::Object(orphans));
        }
        p.languages.insert(code, lang);
    }
    if !p.languages.contains_key(source) {
        return Err(format!("{source}.json (the original language) is missing"));
    }
    Ok(p)
}

fn old_text(t: &Text) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("text".into(), t.text.clone().into());
    for (k, v) in [("context", &t.context), ("from_language", &t.from), ("from_text", &t.from_text), ("from_context", &t.from_context), ("by", &t.by)] {
        if let Some(v) = v {
            o.insert(k.into(), v.clone().into());
        }
    }
    o.extend(t.extra.clone());
    o
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut entries = Map::new();
    for (k, e) in &p.entries {
        let mut o = Map::new();
        o.insert("category".into(), e.category.clone().into());
        o.insert("max".into(), e.max.map_or(Value::Null, Value::from));
        if let Some(v) = &e.vars {
            o.insert("vars".into(), v.clone());
        }
        o.extend(e.extra.clone());
        entries.insert(k.clone(), o.into());
    }
    let cat = serde_json::json!({ "format": 1, "source": p.source_language, "categories": p.categories, "entries": entries });
    write_atomic(&dir.join(CATALOG), &to_json(&cat))?;

    for (code, lang) in &p.languages {
        let mut root = Map::new();
        root.insert("format".into(), 1.into());
        root.insert("language".into(), code.clone().into());
        let Value::Object(mut fields) = serde_json::to_value(lang).unwrap() else { unreachable!() };
        let orphans = fields.remove(ORPHANS);
        root.extend(fields);
        let mut items = Map::new();
        for (k, e) in &p.entries {
            if let Some(t) = e.texts.get(code) {
                // texts emptied by the translator are dropped, as this format expects
                let empty = t.text.is_empty() && t.context.as_deref().unwrap_or("").is_empty() && t.extra.is_empty();
                if !empty {
                    items.insert(k.clone(), old_text(t).into());
                }
            }
        }
        if let Some(Value::Object(o)) = orphans {
            items.extend(o);
        }
        root.insert("entries".into(), items.into());
        write_atomic(&dir.join(format!("{code}.json")), &to_json(&root))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAT: &str = r#"{
  "format": 1,
  "source": "pt_BR",
  "categories": [
    {
      "id": "menus"
    },
    {
      "id": "animals",
      "group": "bichos",
      "internal": true
    }
  ],
  "entries": {
    "PLAY": {
      "category": "menus",
      "max": 12,
      "vars": {}
    },
    "COINS": {
      "category": "animals",
      "max": null,
      "vars": {
        "n": "3"
      }
    }
  }
}
"#;
    const PT: &str = r#"{
  "format": 1,
  "language": "pt_BR",
  "name": "Português (Brasil)",
  "reference": "",
  "number": {
    "thousands": ".",
    "decimal": ","
  },
  "categories": {
    "menus": "Menus",
    "bichos": "Bichos"
  },
  "entries": {
    "PLAY": {
      "text": "Jogar",
      "context": "Botão do menu"
    },
    "COINS": {
      "text": "{n} moedas 🪙",
      "context": ""
    }
  }
}
"#;
    const FR: &str = r#"{
  "format": 1,
  "language": "fr",
  "name": "Français",
  "reference": "pt_BR",
  "entries": {
    "PLAY": {
      "text": "Jouer",
      "context": "",
      "from_language": "pt_BR",
      "from_text": "Jogar",
      "from_context": "Botão do menu",
      "note": "kept"
    },
    "GONE": {
      "text": "Ancien",
      "context": ""
    }
  }
}
"#;

    fn same_files(a: &Path, b: &Path) {
        for f in std::fs::read_dir(a).unwrap().flatten() {
            let n = f.file_name();
            assert_eq!(std::fs::read_to_string(f.path()).unwrap(), std::fs::read_to_string(b.join(&n)).unwrap(), "{n:?} differs");
        }
    }

    #[test]
    fn export_gives_back_the_same_bytes() {
        let a = crate::temp_dir("mc-a");
        for (n, s) in [(CATALOG, CAT), ("pt_BR.json", PT), ("fr.json", FR), ("notes.json", "{\"x\":1}")] {
            std::fs::write(a.join(n), s).unwrap();
        }
        let p = import(&a).unwrap();
        assert_eq!(p.source_language, "pt_BR");
        assert_eq!(p.languages.keys().collect::<Vec<_>>(), ["fr", "pt_BR"], "notes.json is not a language");
        assert_eq!(p.entries["PLAY"].texts["fr"].from.as_deref(), Some("pt_BR"));
        assert_eq!(p.entries["COINS"].max, None);

        // through a .langloc file and back
        let f = a.join("g.langloc");
        p.save(&f).unwrap();
        let b = crate::temp_dir("mc-b");
        export(&Pack::load(&f).unwrap(), &b).unwrap();
        std::fs::remove_file(a.join("notes.json")).unwrap();
        std::fs::remove_file(&f).unwrap();
        same_files(&a, &b);
    }

    #[test]
    fn emptied_text_leaves_the_file() {
        let a = crate::temp_dir("mc-c");
        for (n, s) in [(CATALOG, CAT), ("pt_BR.json", PT), ("fr.json", FR)] {
            std::fs::write(a.join(n), s).unwrap();
        }
        let mut p = import(&a).unwrap();
        let t = p.entries.get_mut("PLAY").unwrap().texts.get_mut("fr").unwrap();
        t.text.clear();
        t.context = None;
        t.extra.clear();
        export(&p, &a).unwrap();
        let fr = read_json(&a.join("fr.json")).unwrap();
        assert!(fr["entries"].get("PLAY").is_none());
        assert!(fr["entries"].get("GONE").is_some());
    }

    #[test]
    fn missing_source_or_newer_format_is_refused() {
        let a = crate::temp_dir("mc-d");
        std::fs::write(a.join(CATALOG), CAT).unwrap();
        assert!(import(&a).unwrap_err().contains("pt_BR.json"));
        std::fs::write(a.join(CATALOG), CAT.replace("\"format\": 1", "\"format\": 2")).unwrap();
        assert!(import(&a).unwrap_err().contains("newer"));
    }

    /// Real game texts, when you have them: LANGLOC_CATALOG=path/to/texts cargo test
    #[test]
    fn real_game_texts_round_trip() {
        let Ok(dir) = std::env::var("LANGLOC_CATALOG") else { return };
        let p = import(Path::new(&dir)).unwrap();
        let b = crate::temp_dir("mc-real");
        export(&p, &b).unwrap();
        same_files(&b, Path::new(&dir));
    }
}
