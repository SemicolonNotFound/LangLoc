//! Tables: one row per text, one column per language. Godot, Unity and spreadsheets use them.
//!   keys,en,fr          id;context;English (en);Deutsch (de)
//!   MENU_PLAY,Play,Jouer
//! The separator (comma, semicolon, tab), line endings and BOM are kept. Columns the app does not use are kept too.

use crate::files::is_code;
use crate::{write_atomic, Mapping, Options, Origin, Pack, Scan};
use indexmap::IndexMap;
use serde_json::{Map, Value};
use std::path::Path;

pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub sep: char,
    pub crlf: bool,
    pub bom: bool,
}

pub fn parse(s: &str) -> Table {
    let bom = s.starts_with('\u{feff}');
    let s = s.trim_start_matches('\u{feff}');
    let crlf = s.contains("\r\n");
    let first = s.lines().next().unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap_or(',');
    let (mut rows, mut row, mut cell) = (vec![], vec![], String::new());
    let mut chars = s.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => cell.push(c),
            (false, '"') if cell.is_empty() => quoted = true,
            (false, c) if c == sep => row.push(std::mem::take(&mut cell)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            (false, c) => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    Table { rows, sep, crlf, bom }
}

pub fn write(t: &Table) -> String {
    let nl = if t.crlf { "\r\n" } else { "\n" };
    let cell = |c: &String| {
        if c.contains([t.sep, '"', '\n', '\r']) || c.starts_with(' ') || c.ends_with(' ') {
            format!("\"{}\"", c.replace('"', "\"\""))
        } else {
            c.clone()
        }
    };
    let body: Vec<String> = t.rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(&t.sep.to_string())).collect();
    format!("{}{}{nl}", if t.bom { "\u{feff}" } else { "" }, body.join(nl))
}

/// "fr", "English (en)", "text_fr", "fr-FR" → the language code in a column name.
pub fn code_in(col: &str) -> Option<String> {
    let c = col.trim();
    if is_code(c) {
        return Some(c.into());
    }
    if let (Some(a), Some(b)) = (c.rfind('('), c.rfind(')')) {
        if a < b && is_code(c[a + 1..b].trim()) {
            return Some(c[a + 1..b].trim().into());
        }
    }
    c.rsplit_once(['_', ' ']).map(|x| x.1).filter(|x| is_code(x)).map(str::to_string)
}

pub(crate) fn is_key(col: &str) -> bool {
    matches!(col.trim().to_lowercase().as_str(), "key" | "keys" | "id" | "ids" | "name" | "string_id" | "stringid" | "identifier" | "term")
}

pub(crate) fn is_context(col: &str) -> bool {
    let c = col.to_lowercase();
    ["context", "comment", "description", "note", "notes", "contexto"].iter().any(|w| c.contains(w))
}

/// A first guess at what each column is: the user checks it in the import dialog.
pub(crate) fn guess(fields: &[String], object_keys: bool) -> Mapping {
    let key = if object_keys { String::new() } else { fields.iter().find(|f| is_key(f)).or(fields.first()).cloned().unwrap_or_default() };
    let context = fields.iter().find(|f| **f != key && is_context(f)).cloned();
    let langs: IndexMap<String, String> = fields.iter().filter(|f| **f != key && Some(*f) != context.as_ref()).filter_map(|f| Some((f.clone(), code_in(f)?))).collect();
    Mapping { key, context, langs, records: String::new() }
}

pub(crate) fn source_guess(m: &Mapping) -> Option<String> {
    m.langs.values().find(|c| c.split(['-', '_']).next() == Some("en")).or(m.langs.values().next()).cloned()
}

pub fn scan(file: &Path) -> Result<Scan, String> {
    let t = parse(&crate::read_text(file)?);
    let fields = t.rows.first().cloned().ok_or_else(|| format!("{}: empty table", file.display()))?;
    let m = guess(&fields, false);
    Ok(Scan { languages: m.langs.values().cloned().collect(), source: source_guess(&m), fields, mapping: Some(m), ..Default::default() })
}

pub fn import(file: &Path, o: &Options) -> Result<Pack, String> {
    let m = o.mapping.clone().ok_or("choose what each column is")?;
    let t = parse(&crate::read_text(file)?);
    let header = t.rows.first().cloned().unwrap_or_default();
    let col = |name: &str| header.iter().position(|h| h == name);
    let key = col(&m.key).ok_or("choose the key column")?;
    let ctx = m.context.as_deref().and_then(col);
    let langs: Vec<(usize, String)> = m.langs.iter().filter_map(|(f, c)| Some((col(f)?, c.clone()))).collect();
    if !langs.iter().any(|(_, c)| *c == o.source) {
        return Err(format!("no column is marked as {}, the original language", o.source));
    }
    let dir = file.parent().unwrap_or(Path::new("."));
    let mut p = Pack::new(&crate::project_name(dir), &o.source);
    let mut order = langs.clone();
    order.sort_by_key(|(_, c)| *c != o.source);
    for row in t.rows.iter().skip(1) {
        let cell = |i: usize| row.get(i).cloned().unwrap_or_default();
        let mut k = cell(key);
        if k.trim().is_empty() {
            continue;
        }
        while p.entries.contains_key(&k) {
            k.push('#'); // shortcut: a repeated key gets a suffix so no row is lost
        }
        for (i, code) in &order {
            let text = cell(*i);
            if *code == o.source || !text.is_empty() {
                crate::put(&mut p, &k, code, text, if *code == o.source { ctx.map(cell).filter(|c| !c.is_empty()) } else { None });
            }
        }
        let used: Vec<usize> = std::iter::once(key).chain(ctx).chain(langs.iter().map(|x| x.0)).collect();
        let rest: Map<String, Value> = header.iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(i, h)| (h.clone(), cell(i).into())).collect();
        if !rest.is_empty() {
            p.entries.get_mut(&k).unwrap().extra.insert("columns".into(), Value::Object(rest));
        }
    }
    for (_, c) in &langs {
        p.languages.insert(c.clone(), Default::default());
    }
    crate::fill_categories(&mut p);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    p.origin = Some(serde_json::json!({
        "format": "csv", "path": dir, "file": name, "mapping": m, "header": header,
        "sep": t.sep.to_string(), "crlf": t.crlf, "bom": t.bom,
    }));
    Ok(p)
}

pub fn export(p: &Pack, dir: &Path) -> Result<(), String> {
    let o = Origin::of(p)?;
    let m = o.mapping.clone().unwrap_or_default();
    let mut header: Vec<String> = o.extra.get("header").and_then(|h| serde_json::from_value(h.clone()).ok()).unwrap_or_default();
    let mut lang_of: IndexMap<String, String> = m.langs.clone();
    for code in p.languages.keys() {
        if !lang_of.values().any(|c| c == code) {
            header.push(code.clone());
            lang_of.insert(code.clone(), code.clone());
        }
    }
    let mut rows = vec![header.clone()];
    for (k, e) in &p.entries {
        let row = header
            .iter()
            .map(|h| {
                if *h == m.key {
                    k.trim_end_matches('#').to_string()
                } else if Some(h) == m.context.as_ref() {
                    e.texts.get(&p.source_language).and_then(|t| t.context.clone()).unwrap_or_default()
                } else if let Some(code) = lang_of.get(h) {
                    e.texts.get(code).map(|t| t.text.clone()).unwrap_or_default()
                } else {
                    e.extra.get("columns").and_then(|c| c.get(h)).and_then(Value::as_str).unwrap_or_default().to_string()
                }
            })
            .collect();
        rows.push(row);
    }
    let t = Table {
        rows,
        sep: o.str("sep").and_then(|s| s.chars().next()).unwrap_or(','),
        crlf: o.extra.get("crlf").and_then(Value::as_bool).unwrap_or(false),
        bom: o.extra.get("bom").and_then(Value::as_bool).unwrap_or(false),
    };
    write_atomic(&dir.join(o.str("file").unwrap_or("texts.csv")), &write(&t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_newlines_and_separators() {
        let s = "\u{feff}id;Comment;English (en);Français (fr)\r\nA;Title, big;\"Say \"\"hi\"\"\";\"Ligne 1\nLigne 2\"\r\n";
        let t = parse(s);
        assert_eq!((t.sep, t.crlf, t.bom), (';', true, true));
        assert_eq!(t.rows[1], ["A", "Title, big", "Say \"hi\"", "Ligne 1\nLigne 2"]);
        assert_eq!(write(&t), s, "written back byte for byte");
    }

    #[test]
    fn guesses_the_columns_and_round_trips() {
        let d = crate::temp_dir("csv");
        let s = "keys,en,fr,notes for us\nMENU_PLAY,Play,Jouer,big button\nMENU_QUIT,Quit,,\n";
        std::fs::write(d.join("texts.csv"), s).unwrap();
        let sc = crate::scan(&d.join("texts.csv")).unwrap();
        let m = sc.mapping.clone().unwrap();
        assert_eq!((m.key.as_str(), m.context.as_deref(), sc.source.as_deref()), ("keys", Some("notes for us"), Some("en")));
        assert_eq!(m.langs.values().collect::<Vec<_>>(), ["en", "fr"]);

        let mut p = crate::import(&sc.file, &Options { source: "en".into(), mapping: Some(m), ..Default::default() }).unwrap();
        assert_eq!(p.entries["MENU_PLAY"].texts["en"].context.as_deref(), Some("big button"));
        assert!(p.entries["MENU_QUIT"].texts.get("fr").is_none());
        crate::export(&p, &d).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("texts.csv")).unwrap(), s);

        p.languages.insert("de".into(), Default::default());
        crate::put(&mut p, "MENU_QUIT", "de", "Beenden".into(), None);
        crate::export(&p, &d).unwrap();
        assert!(std::fs::read_to_string(d.join("texts.csv")).unwrap().contains("MENU_QUIT,Quit,,,Beenden"));
    }

    #[test]
    fn codes_in_column_names() {
        assert_eq!(code_in("English (en)").as_deref(), Some("en"));
        assert_eq!(code_in("text_pt-BR").as_deref(), Some("pt-BR"));
        assert_eq!(code_in("Notes"), None);
    }
}
