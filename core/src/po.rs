//! Gettext PO/POT, used by Godot and many open source games: fr.po, locale/fr/LC_MESSAGES/game.po, game.pot.
//! The original text is msgid itself, so the original language has no file. Each .po is one language.
//!   #. Title screen button        ← context for translators
//!   #: menu.gd:12
//!   #, fuzzy                       ← the translation needs a look: shown as "review"
//!   msgctxt "menu"
//!   msgid "Play"
//!   msgstr "Jouer"
//! Plurals become one text per form: "key", "key[1]", "key[2]"...
//! Export only rewrites msgstr, translator comments and the fuzzy flag: every other line is kept as it was.

use crate::files::Layout;
use crate::{write_atomic, Files, Options, Origin, Pack, Scan, Text};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Item {
    /// Comment lines, except translator comments ("# ") and flags ("#,"), which are rewritten.
    pub comments: Vec<String>,
    pub translator: Vec<String>,
    pub flags: Vec<String>,
    /// msgctxt, msgid and msgid_plural lines exactly as written.
    pub id_lines: Vec<String>,
    pub ctxt: Option<String>,
    pub id: String,
    pub plural: Option<String>,
    pub strs: Vec<String>,
}

impl Item {
    pub fn key(&self) -> String {
        match &self.ctxt {
            Some(c) => format!("{c}::{}", self.id),
            None => self.id.clone(),
        }
    }
    fn is_header(&self) -> bool {
        self.id.is_empty() && self.ctxt.is_none()
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let inner = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(s);
    let mut out = String::new();
    let mut it = inner.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\t', "\\t").replace('\r', "\\r").replace('\n', "\\n"))
}

pub fn parse(s: &str) -> Vec<Item> {
    #[derive(PartialEq)]
    enum F {
        None,
        Ctxt,
        Id,
        Plural,
        Str(usize),
    }
    let mut items = vec![];
    let mut it = Item::default();
    let mut field = F::None;
    let mut started = false;
    let flush = |it: &mut Item, items: &mut Vec<Item>, started: &mut bool| {
        if *started {
            items.push(std::mem::take(it));
        }
        *started = false;
    };
    for line in s.trim_start_matches('\u{feff}').lines() {
        let l = line.trim_end_matches('\r');
        let t = l.trim_start();
        if t.is_empty() {
            flush(&mut it, &mut items, &mut started);
            field = F::None;
            continue;
        }
        // a comment after msgstr starts the next entry, even without a blank line
        if t.starts_with('#') && matches!(field, F::Str(_)) {
            flush(&mut it, &mut items, &mut started);
            field = F::None;
        }
        started = true;
        if let Some(f) = t.strip_prefix("#,") {
            it.flags.extend(f.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()));
        } else if t == "#" || t.starts_with("# ") {
            it.translator.push(t.strip_prefix('#').unwrap().trim_start().to_string());
        } else if t.starts_with('#') {
            it.comments.push(l.to_string());
        } else if let Some(r) = t.strip_prefix("msgctxt ") {
            it.ctxt = Some(unquote(r));
            it.id_lines.push(l.into());
            field = F::Ctxt;
        } else if let Some(r) = t.strip_prefix("msgid_plural ") {
            it.plural = Some(unquote(r));
            it.id_lines.push(l.into());
            field = F::Plural;
        } else if let Some(r) = t.strip_prefix("msgid ") {
            it.id = unquote(r);
            it.id_lines.push(l.into());
            field = F::Id;
        } else if let Some(r) = t.strip_prefix("msgstr[") {
            let (n, rest) = r.split_once(']').unwrap_or(("0", r));
            let n: usize = n.parse().unwrap_or(0);
            if it.strs.len() <= n {
                it.strs.resize(n + 1, String::new());
            }
            it.strs[n] = unquote(rest.trim());
            field = F::Str(n);
        } else if let Some(r) = t.strip_prefix("msgstr ") {
            it.strs = vec![unquote(r)];
            field = F::Str(0);
        } else if t.starts_with('"') {
            let more = unquote(t);
            match field {
                F::Ctxt => it.ctxt.get_or_insert_default().push_str(&more),
                F::Id => it.id.push_str(&more),
                F::Plural => it.plural.get_or_insert_default().push_str(&more),
                F::Str(n) => it.strs[n].push_str(&more),
                F::None => {}
            }
            if field != F::None && !matches!(field, F::Str(_)) {
                it.id_lines.push(l.into());
            }
        }
    }
    flush(&mut it, &mut items, &mut started);
    items
}

pub fn write(items: &[Item]) -> String {
    let mut out = vec![];
    for it in items {
        let mut lines: Vec<String> = it.translator.iter().map(|c| if c.is_empty() { "#".into() } else { format!("# {c}") }).collect();
        lines.extend(it.comments.iter().cloned());
        if !it.flags.is_empty() {
            lines.push(format!("#, {}", it.flags.join(", ")));
        }
        lines.extend(it.id_lines.iter().cloned());
        let str_line = |name: String, s: &str| -> Vec<String> {
            // long texts with line breaks are written one line per line, as gettext tools do
            if s.contains('\n') && s.trim_end_matches('\n').contains('\n') {
                let mut v = vec![format!("{name} \"\"")];
                v.extend(s.split_inclusive('\n').map(quote));
                v
            } else {
                vec![format!("{name} {}", quote(s))]
            }
        };
        if it.id_lines.is_empty() && it.strs.is_empty() {
            // a comment-only block (obsolete entries): kept as it was
        } else if it.plural.is_some() {
            for (i, s) in it.strs.iter().enumerate() {
                lines.extend(str_line(format!("msgstr[{i}]"), s));
            }
        } else {
            lines.extend(str_line("msgstr".into(), it.strs.first().map_or("", |s| s.as_str())));
        }
        out.push(lines.join("\n"));
    }
    out.join("\n\n") + "\n"
}

fn header_field(items: &[Item], name: &str) -> Option<String> {
    let h = items.iter().find(|i| i.is_header())?;
    h.strs.first()?.lines().find_map(|l| l.strip_prefix(&format!("{name}:")).map(|v| v.trim().to_string())).filter(|v| !v.is_empty())
}

fn set_header_field(items: &mut [Item], name: &str, value: &str) {
    if let Some(h) = items.iter_mut().find(|i| i.is_header()) {
        let s = h.strs.first().cloned().unwrap_or_default();
        let mut found = false;
        let mut lines: Vec<String> = s
            .split_inclusive('\n')
            .map(|l| {
                if l.starts_with(&format!("{name}:")) {
                    found = true;
                    format!("{name}: {value}\n")
                } else {
                    l.to_string()
                }
            })
            .collect();
        if !found {
            lines.push(format!("{name}: {value}\n"));
        }
        h.strs = vec![lines.concat()];
    }
}

fn read(f: &Path) -> Result<Vec<Item>, String> {
    Ok(parse(&crate::read_text(f)?))
}

/// A .pot has no language: its layout comes from a .po next to it.
fn a_po_near(file: &Path) -> Option<PathBuf> {
    let dir = file.parent()?;
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    for d in [dir.to_path_buf()].into_iter().chain(list.clone().into_iter().filter(|p| p.is_dir())) {
        list.extend(std::fs::read_dir(d.join("LC_MESSAGES")).into_iter().flatten().flatten().map(|e| e.path()));
    }
    list.sort();
    list.into_iter().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("po")))
}

fn language_of(f: &Path) -> Option<String> {
    read(f).ok().and_then(|i| header_field(&i, "Language"))
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    let is_pot = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("pot"));
    let po = if is_pot { a_po_near(file) } else { Some(file.to_path_buf()) };
    let mut s = match &po {
        Some(f) => crate::scan_languages(f, language_of(f).as_deref(), |p| read(p).is_ok()),
        None => Scan::default(),
    };
    // msgid is the original, usually English: it has no file of its own
    s.source = Some("en".into());
    s.languages.retain(|c| c != "en");
    Ok(s)
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let is_pot = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("pot"));
    let po = if is_pot { a_po_near(file) } else { Some(file.to_path_buf()) };
    let f = match &po {
        Some(p) => Files::pick(p, language_of(p).as_deref(), o, false)?,
        None => Files { dir: file.parent().unwrap_or(Path::new(".")).into(), pattern: None, files: Default::default() },
    };
    let template = if is_pot { Some(file.to_path_buf()) } else { pot_near(&f.dir) };
    let mut p = Pack::new(&crate::project_name(&f.dir), &o.source);
    p.languages.insert(o.source.clone(), Default::default());
    let mut sources: Vec<(String, Vec<Item>)> = vec![];
    if let Some(t) = &template {
        sources.push((o.source.clone(), read(t)?));
    }
    for (code, path) in &f.files {
        sources.push((code.clone(), read(path)?));
    }
    for (code, items) in &sources {
        let is_src = *code == o.source;
        for it in items.iter().filter(|i| !i.is_header() && !i.id_lines.is_empty()) {
            let forms = if it.plural.is_some() { it.strs.len().max(2) } else { 1 };
            for n in 0..forms {
                let key = if n == 0 { it.key() } else { format!("{}[{n}]", it.key()) };
                let original = if n == 0 { it.id.clone() } else { it.plural.clone().unwrap_or_default() };
                if !p.entries.contains_key(&key) {
                    let ctx: Vec<String> = it.comments.iter().filter_map(|c| c.strip_prefix("#.").map(|x| x.trim().to_string())).collect();
                    let mut ctx = ctx.join("\n");
                    if forms > 1 {
                        ctx = format!("{ctx}\n(plural form {n})").trim().to_string();
                    }
                    crate::put(&mut p, &key, &o.source, original, Some(ctx).filter(|c| !c.is_empty()));
                    let e = p.entries.get_mut(&key).unwrap();
                    e.category = it.ctxt.clone().unwrap_or_default();
                }
                if !is_src {
                    let text = it.strs.get(n).cloned().unwrap_or_default();
                    let mut t = Text { text, ..Default::default() };
                    t.context = Some(it.translator.join("\n")).filter(|c| !c.is_empty());
                    t.from = Some(o.source.clone());
                    t.from_text = p.entries.get(&key).and_then(|e| e.texts.get(&o.source)).map(|x| x.text.clone());
                    if it.flags.iter().any(|f| f == "fuzzy") {
                        t.extra.insert("fuzzy".into(), true.into());
                    }
                    if !t.text.is_empty() || t.context.is_some() {
                        p.entries.get_mut(&key).unwrap().texts.insert(code.clone(), t);
                    }
                }
            }
        }
        if !is_src {
            p.languages.insert(code.clone(), Default::default());
        }
    }
    crate::fill_categories(&mut p);
    let mut origin = f.origin("po");
    if let Some(t) = template {
        origin["template"] = crate::files::rel(&f.dir, &t).into();
    }
    p.origin = Some(origin);
    Ok(p)
}

fn pot_near(dir: &Path) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pot"))).collect();
    v.sort();
    v.into_iter().next()
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    let template = o.str("template").and_then(|t| o.existing(dir, t)).or_else(|| o.files.keys().find_map(|c| o.file_of(dir, c)));
    for code in p.languages.keys().filter(|c| **c != p.source_language) {
        let (mut items, fresh) = match o.file_of(dir, code) {
            Some(f) => (read(&f)?, false),
            None => (read(template.as_deref().ok_or("no .po or .pot file to start a new language from")?)?, true),
        };
        if fresh {
            set_header_field(&mut items, "Language", code);
        }
        for it in items.iter_mut().filter(|i| !i.is_header() && !i.id_lines.is_empty()) {
            let forms = if it.plural.is_some() { it.strs.len().max(2) } else { 1 };
            it.strs.resize(forms, String::new());
            let mut fuzzy = false;
            let mut notes = None;
            for n in 0..forms {
                let key = if n == 0 { it.key() } else { format!("{}[{n}]", it.key()) };
                let t = p.entries.get(&key).and_then(|e| e.texts.get(code));
                it.strs[n] = t.map(|t| t.text.clone()).unwrap_or_default();
                fuzzy |= t.is_some_and(|t| t.extra.get("fuzzy") == Some(&Value::Bool(true)));
                if n == 0 {
                    notes = t.and_then(|t| t.context.clone());
                }
            }
            it.flags.retain(|f| f != "fuzzy");
            if fuzzy {
                it.flags.insert(0, "fuzzy".into());
            }
            it.translator = notes.map(|n| n.lines().map(str::to_string).collect()).unwrap_or_default();
        }
        let out = match o.files.get(code) {
            Some(f) => dir.join(f),
            None => {
                let layout = o.pattern.as_ref().map(|pt| Layout { dir: dir.into(), pattern: pt.clone() });
                crate::files::new_file(layout.as_ref(), dir, o.str("template").or(o.files.values().next().map(|s| s.as_str())).unwrap_or("texts.po"), code)
                    .with_extension("po")
            }
        };
        // shortcut: a new language keeps the template's Plural-Forms line; translators fix it in the header if their language has more forms
        write_atomic(&out, &write(&items))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FR: &str = r#"msgid ""
msgstr ""
"Language: fr\n"
"Plural-Forms: nplurals=2; plural=(n > 1);\n"

#. Title screen button
#: menu.gd:12
msgctxt "menu"
msgid "Play"
msgstr "Jouer"

# check the tone
#, fuzzy
msgid "Quit"
msgstr "Quitter"

msgid "One coin"
msgid_plural "{n} coins"
msgstr[0] "Un œuf"
msgstr[1] "{n} œufs"

msgid ""
"Line one\n"
"Line two"
msgstr ""

#~ msgid "Old"
#~ msgstr "Vieux"
"#;

    #[test]
    fn parse_and_write_back_the_same() {
        assert_eq!(write(&parse(FR)), FR);
        let items = parse(FR);
        assert_eq!(items[1].key(), "menu::Play");
        assert_eq!(items[4].id, "Line one\nLine two");
        assert_eq!(header_field(&items, "Language").as_deref(), Some("fr"));
    }

    #[test]
    fn import_translate_export() {
        let d = crate::temp_dir("po");
        std::fs::write(d.join("fr.po"), FR).unwrap();
        let s = crate::scan(&d.join("fr.po")).unwrap();
        assert_eq!((s.kind.as_str(), s.languages.clone(), s.source.as_deref()), ("po", vec!["fr".to_string()], Some("en")));

        let mut p = crate::import(&s.file, &Options { source: "en".into(), languages: vec!["fr".into()], ..Default::default() }).unwrap();
        assert_eq!(p.entries["menu::Play"].texts["en"].context.as_deref(), Some("Title screen button"));
        assert_eq!(p.entries["One coin[1]"].texts["en"].text, "{n} coins");
        assert_eq!(p.entries["Quit"].texts["fr"].extra.get("fuzzy"), Some(&Value::Bool(true)));
        assert_eq!(p.entries["Quit"].texts["fr"].context.as_deref(), Some("check the tone"));
        assert_eq!(p.entries["menu::Play"].category, "menu");

        crate::export(&p, &d).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("fr.po")).unwrap(), FR, "nothing changed, same file");

        let q = p.entries.get_mut("Quit").unwrap().texts.get_mut("fr").unwrap();
        q.text = "Sortir".into();
        q.extra.remove("fuzzy");
        p.languages.insert("de".into(), Default::default());
        crate::put(&mut p, "menu::Play", "de", "Spielen".into(), None);
        crate::export(&p, &d).unwrap();
        let fr = std::fs::read_to_string(d.join("fr.po")).unwrap();
        assert!(fr.contains("# check the tone\nmsgid \"Quit\"\nmsgstr \"Sortir\""), "{fr}");
        let de = std::fs::read_to_string(d.join("de.po")).unwrap();
        assert!(de.contains("\"Language: de\\n\"") && de.contains("msgstr \"Spielen\"") && de.contains("msgstr[1] \"\""), "{de}");
    }
}
