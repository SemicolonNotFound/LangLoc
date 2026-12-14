//! XLIFF 1.2 and 2.0, the format of professional translation tools (Xcode, Unity, Trados, memoQ...).
//! Each file holds the original and one translation: game.fr.xlf, game.de.xlf. Notes are the context.
//! Export only rewrites <target> contents and the target language: every other byte of the file stays as it was.
//! Texts with inline tags (<g>, <x/>, <ph>) are shown with their tags, which translators must keep.

use crate::files::Layout;
use crate::{write_atomic, Options, Origin, Pack, Scan, Text};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Unit {
    pub key: String,
    source_tag: usize,
    source: (usize, usize),
    source_end: usize,
    target: Option<(usize, usize)>,
    empty_target: Option<(usize, usize)>,
    pub notes: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Doc {
    pub v2: bool,
    pub source_lang: String,
    pub target_lang: Option<String>,
    lang_tag: (usize, usize),
    pub units: Vec<Unit>,
}

fn name(e: &BytesStart) -> String {
    e.local_name().as_ref().to_string()
}

fn attr(e: &BytesStart, key: &str) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == key).map(|a| unescape(&a.value))
}

fn unescape(s: &str) -> String {
    quick_xml::escape::unescape(s).map(|c| c.to_string()).unwrap_or_else(|_| s.to_string())
}

/// The text inside a tag: plain text unescaped, or the raw markup when it has inline tags.
pub fn inner(s: &str, r: (usize, usize)) -> (String, bool) {
    let raw = &s[r.0..r.1];
    if raw.contains('<') { (raw.to_string(), true) } else { (unescape(raw), false) }
}

pub fn parse(s: &str) -> Result<Doc, String> {
    let mut r = Reader::from_str(s);
    let mut doc = Doc::default();
    let mut stack: Vec<String> = vec![];
    let (mut unit_id, mut file_id, mut seg) = (String::new(), String::new(), 0usize);
    let mut files = vec![];
    let mut unit_notes: Vec<String> = vec![];
    let mut cur: Option<Unit> = None;
    let (mut src_start, mut tgt_start, mut note_start) = (0, 0, 0);
    let in_unit = |stack: &[String]| stack.last().is_some_and(|p| p == "trans-unit" || p == "segment");
    loop {
        let before = r.buffer_position() as usize;
        let ev = r.read_event().map_err(|e| format!("XML: {e}"))?;
        let after = r.buffer_position() as usize;
        match ev {
            Event::Start(e) => {
                let n = name(&e);
                match n.as_str() {
                    "xliff" => {
                        doc.v2 = attr(&e, "version").is_some_and(|v| v.starts_with('2'));
                        if doc.v2 {
                            doc.source_lang = attr(&e, "srcLang").unwrap_or_default();
                            doc.target_lang = attr(&e, "trgLang");
                            doc.lang_tag = (before, after);
                        }
                    }
                    "file" => {
                        file_id = attr(&e, "id").or_else(|| attr(&e, "original")).unwrap_or_default();
                        files.push(file_id.clone());
                        if !doc.v2 && files.len() == 1 {
                            doc.source_lang = attr(&e, "source-language").unwrap_or_default();
                            doc.target_lang = attr(&e, "target-language");
                            doc.lang_tag = (before, after);
                        }
                    }
                    "trans-unit" | "unit" => {
                        unit_id = attr(&e, "id").unwrap_or_default();
                        seg = 0;
                        unit_notes.clear();
                        if n == "trans-unit" {
                            cur = Some(Unit { key: unit_id.clone(), ..Default::default() });
                        }
                    }
                    "segment" => {
                        seg += 1;
                        let key = if seg == 1 { unit_id.clone() } else { format!("{unit_id}#{seg}") };
                        cur = Some(Unit { key, notes: unit_notes.clone(), ..Default::default() });
                    }
                    "source" if in_unit(&stack) => {
                        src_start = after;
                        if let Some(u) = cur.as_mut() {
                            u.source_tag = before;
                        }
                    }
                    "target" if in_unit(&stack) => tgt_start = after,
                    "note" => note_start = after,
                    _ => {}
                }
                stack.push(n);
            }
            Event::Empty(e) => {
                if name(&e) == "target" && in_unit(&stack) {
                    if let Some(u) = cur.as_mut() {
                        u.empty_target = Some((before, after));
                    }
                }
            }
            Event::End(_) => {
                let n = stack.pop().unwrap_or_default();
                let unit_level = in_unit(&stack);
                match n.as_str() {
                    "source" if unit_level => {
                        if let Some(u) = cur.as_mut() {
                            u.source = (src_start, before);
                            u.source_end = after;
                        }
                    }
                    "target" if unit_level => {
                        if let Some(u) = cur.as_mut() {
                            u.target = Some((tgt_start, before));
                        }
                    }
                    "note" => {
                        let t = unescape(s[note_start..before].trim());
                        match cur.as_mut() {
                            Some(u) if !doc.v2 => u.notes.push(t),
                            _ => unit_notes.push(t),
                        }
                    }
                    "trans-unit" | "segment" => {
                        if let Some(mut u) = cur.take() {
                            if files.len() > 1 {
                                u.key = format!("{file_id}/{}", u.key);
                            }
                            doc.units.push(u);
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if doc.units.is_empty() {
        return Err("no translation units found in this XLIFF".into());
    }
    Ok(doc)
}

/// The file with each unit's target set from `get` (None leaves it; `clear` empties targets that came from another language).
fn render(s: &str, doc: &Doc, get: &dyn Fn(&str) -> Option<String>, markup: &dyn Fn(&str) -> bool, lang: Option<&str>, clear: bool) -> String {
    let mut edits: Vec<(usize, usize, String)> = vec![];
    if let Some(code) = lang {
        let (a, b) = doc.lang_tag;
        let tag = &s[a..b];
        let attr = if doc.v2 { "trgLang" } else { "target-language" };
        match tag.find(&format!("{attr}=")) {
            Some(i) => {
                let q = a + i + attr.len() + 1;
                let quote = &s[q..q + 1];
                let end = s[q + 1..].find(quote).map_or(q + 1, |j| q + 1 + j);
                edits.push((q + 1, end, code.into()));
            }
            None => {
                let at = if tag.ends_with("/>") { b - 2 } else { b - 1 };
                edits.push((at, at, format!(" {attr}=\"{code}\"")));
            }
        }
    }
    for u in &doc.units {
        let content = match get(&u.key) {
            Some(t) if markup(&u.key) => t,
            Some(t) => quick_xml::escape::partial_escape(t.as_str()).to_string(),
            None if clear => String::new(),
            None => continue,
        };
        match (u.target, u.empty_target) {
            (Some((a, b)), _) => edits.push((a, b, content)),
            (None, Some((a, b))) => edits.push((a, b, format!("<target>{content}</target>"))),
            (None, None) if !content.is_empty() => {
                let line = s[..u.source_tag].rfind('\n').map_or(0, |i| i + 1);
                let indent: String = s[line..u.source_tag].chars().take_while(|c| c.is_whitespace()).collect();
                edits.push((u.source_end, u.source_end, format!("\n{indent}<target>{content}</target>")));
            }
            _ => {}
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = s.to_string();
    for (a, b, t) in edits {
        out.replace_range(a..b, &t);
    }
    out
}

fn xliffs_near(file: &Path) -> Vec<PathBuf> {
    let dir = file.parent().unwrap_or(Path::new("."));
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.flatten().map(|e| e.path()).collect::<Vec<PathBuf>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlf") || e.eq_ignore_ascii_case("xliff")))
        .collect();
    v.sort();
    v
}

/// Every XLIFF next to this one with the same original language, by its target language.
fn siblings(file: &Path, source: &str) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    for f in xliffs_near(file) {
        let Ok(s) = crate::read_text(&f) else { continue };
        let Ok(d) = parse(&s) else { continue };
        if let (true, Some(t)) = (d.source_lang == source, d.target_lang) {
            if !out.iter().any(|(c, _)| *c == t) {
                out.push((t, f));
            }
        }
    }
    out
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    let d = parse(&crate::read_text(file)?)?;
    let languages = siblings(file, &d.source_lang).into_iter().map(|x| x.0).collect();
    Ok(Scan { languages, source: Some(d.source_lang).filter(|s| !s.is_empty()), language: d.target_lang, ..Default::default() })
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let s = crate::read_text(file)?;
    let first = parse(&s)?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let mut p = Pack::new(&crate::project_name(dir), &o.source);
    p.languages.insert(o.source.clone(), Default::default());
    let chosen: Vec<(String, PathBuf)> = siblings(file, &first.source_lang).into_iter().filter(|(c, _)| o.languages.contains(c)).collect();
    // the original texts come from the opened file
    for u in &first.units {
        let (text, markup) = inner(&s, u.source);
        crate::put(&mut p, &u.key, &o.source, text, Some(u.notes.join("\n")).filter(|n| !n.is_empty()));
        let e = p.entries.get_mut(&u.key).unwrap();
        e.category = u.key.split_once('/').map(|x| x.0.to_string()).unwrap_or_default();
        if markup {
            e.extra.insert("markup".into(), true.into());
        }
    }
    for (code, f) in &chosen {
        let s = crate::read_text(f)?;
        let d = parse(&s)?;
        for u in &d.units {
            let Some(r) = u.target else { continue };
            let (text, _) = inner(&s, r);
            if text.is_empty() {
                continue;
            }
            if let Some(e) = p.entries.get_mut(&u.key) {
                let from_text = e.texts.get(&o.source).map(|t| t.text.clone());
                e.texts.insert(code.clone(), Text { text, from: Some(o.source.clone()), from_text, ..Default::default() });
            }
        }
        p.languages.insert(code.clone(), Default::default());
    }
    crate::fill_categories(&mut p);
    let files: serde_json::Map<String, serde_json::Value> = chosen.iter().map(|(c, f)| (c.clone(), crate::files::rel(dir, f).into())).collect();
    p.origin = Some(serde_json::json!({ "format": "xliff", "path": dir, "files": files, "template": crate::files::rel(dir, file) }));
    Ok(p)
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    let template = o.str("template").and_then(|t| o.existing(dir, t)).ok_or("the original XLIFF file was not found")?;
    for code in p.languages.keys().filter(|c| **c != p.source_language) {
        let own = o.file_of(dir, code);
        let fresh = own.is_none();
        let base = own.clone().unwrap_or(template.clone());
        let s = crate::read_text(&base)?;
        let doc = parse(&s)?;
        let get = |k: &str| p.entries.get(k).and_then(|e| e.texts.get(code)).map(|t| t.text.clone()).filter(|t| !t.is_empty());
        let markup = |k: &str| p.entries.get(k).is_some_and(|e| e.extra.contains_key("markup"));
        let fresh_from_other = fresh && doc.target_lang.as_deref() != Some(code);
        let out = render(&s, &doc, &get, &markup, fresh.then_some(code.as_str()), fresh_from_other);
        let path = match o.files.get(code) {
            Some(f) => dir.join(f),
            None => {
                let layout = doc.target_lang.as_deref().and_then(|t| Layout::of(&template, Some(t))).map(|(l, _)| Layout { dir: dir.into(), pattern: l.pattern });
                crate::files::new_file(layout.as_ref(), dir, o.str("template").unwrap_or("texts.xlf"), code)
            }
        };
        write_atomic(&path, &out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const V12: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
  <file source-language="en" target-language="fr" datatype="plaintext" original="game">
    <body>
      <trans-unit id="play">
        <source>Play &amp; win</source>
        <target state="translated">Jouer &amp; gagner</target>
        <note>Title screen button</note>
      </trans-unit>
      <trans-unit id="coins">
        <source>You have <x id="1"/> coins</source>
      </trans-unit>
      <trans-unit id="quit">
        <source>Quit</source>
        <target/>
        <alt-trans><source>Quit</source><target>Sortir</target></alt-trans>
      </trans-unit>
    </body>
  </file>
</xliff>
"#;

    const V20: &str = r#"<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="de">
 <file id="f1">
  <unit id="hello">
   <notes><note>Greeting</note></notes>
   <segment><source>Hello</source><target>Hallo</target></segment>
   <segment><source>Bye</source></segment>
  </unit>
 </file>
</xliff>
"#;

    #[test]
    fn reads_both_versions() {
        let d = parse(V12).unwrap();
        assert_eq!((d.source_lang.as_str(), d.target_lang.as_deref(), d.units.len()), ("en", Some("fr"), 3));
        assert_eq!(inner(V12, d.units[0].source), ("Play & win".to_string(), false));
        assert_eq!(inner(V12, d.units[1].source), ("You have <x id=\"1\"/> coins".to_string(), true));
        assert_eq!(d.units[0].notes, ["Title screen button"]);
        assert!(d.units[2].empty_target.is_some() && d.units[2].target.is_none(), "alt-trans is not the unit's target");
        let d2 = parse(V20).unwrap();
        assert_eq!(d2.units.iter().map(|u| u.key.as_str()).collect::<Vec<_>>(), ["hello", "hello#2"]);
        assert_eq!(d2.units[1].notes, ["Greeting"]);
    }

    #[test]
    fn import_translate_export_only_touches_targets() {
        let d = crate::temp_dir("xlf");
        std::fs::write(d.join("game.fr.xlf"), V12).unwrap();
        let s = crate::scan(&d.join("game.fr.xlf")).unwrap();
        assert_eq!((s.kind.as_str(), s.source.as_deref(), s.languages.clone()), ("xliff", Some("en"), vec!["fr".to_string()]));
        let mut p = crate::import(&s.file, &Options { source: "en".into(), languages: vec!["fr".into()], ..Default::default() }).unwrap();
        assert_eq!(p.entries["play"].texts["fr"].text, "Jouer & gagner");
        assert_eq!(p.entries["play"].texts["en"].context.as_deref(), Some("Title screen button"));
        assert!(p.entries["coins"].extra.contains_key("markup"));

        crate::export(&p, &d).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("game.fr.xlf")).unwrap(), V12, "nothing changed, same bytes");

        crate::put(&mut p, "quit", "fr", "Quitter".into(), None);
        crate::put(&mut p, "coins", "fr", "Tu as <x id=\"1\"/> pièces".into(), None);
        p.languages.insert("de".into(), Default::default());
        crate::put(&mut p, "play", "de", "Spielen <3".into(), None);
        crate::export(&p, &d).unwrap();
        let fr = std::fs::read_to_string(d.join("game.fr.xlf")).unwrap();
        assert!(fr.contains("<target>Quitter</target>\n        <alt-trans>"), "{fr}");
        assert!(fr.contains("<source>You have <x id=\"1\"/> coins</source>\n        <target>Tu as <x id=\"1\"/> pièces</target>"), "{fr}");
        let de = std::fs::read_to_string(d.join("game.de.xlf")).unwrap();
        assert!(de.contains("target-language=\"de\"") && de.contains("<target state=\"translated\">Spielen &lt;3</target>"), "{de}");
        assert!(!de.contains("Jouer"), "French targets are not left in the German file");
    }
}
