//! Bringing back the files translators and reviewers return.
//! - A text changed by one person goes in.
//! - The same line translated differently by two people (in these files, or one already in the project) is a conflict:
//!   nothing is applied for it and the developer picks.
//! - Reviews never change texts: they add suggestions that the developer accepts or rejects.

use crate::{Pack, Purpose, Text};
use indexmap::IndexMap;
use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Conflict {
    pub key: String,
    pub language: String,
    pub current: Option<Text>,
    pub options: Vec<Text>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct FileReport {
    pub name: String,
    pub language: Option<String>,
    pub author: Option<String>,
    pub purpose: Purpose,
    pub version: String,
    pub error: Option<String>,
}

#[derive(Serialize, Debug, Default, Clone, PartialEq)]
pub struct Report {
    pub applied: usize,
    pub suggestions: usize,
    /// Texts whose key no longer exists in the project.
    pub unknown: usize,
    pub conflicts: Vec<Conflict>,
    pub files: Vec<FileReport>,
}

fn same(a: &Text, b: &Text) -> bool {
    a.text == b.text && a.context.as_deref().unwrap_or("") == b.context.as_deref().unwrap_or("")
}

pub fn merge(project: &mut Pack, incoming: &[(String, Pack)]) -> Report {
    let mut r = Report::default();
    let mut changes: IndexMap<(String, String), Vec<Text>> = IndexMap::new();
    for (name, inc) in incoming {
        let mut f = FileReport { name: name.clone(), language: inc.language.clone(), author: inc.author.clone(), purpose: inc.purpose, version: inc.version.clone(), error: None };
        if inc.project.id != project.project.id {
            f.error = Some(format!("from another project: {}", inc.project.name));
            r.files.push(f);
            continue;
        }
        r.files.push(f);
        for (code, lang) in &inc.languages {
            project.languages.entry(code.clone()).or_insert_with(|| lang.clone());
        }
        for (k, e) in &inc.entries {
            let Some(pe) = project.entries.get_mut(k) else {
                r.unknown += 1;
                continue;
            };
            for (code, t) in &e.texts {
                if *code == project.source_language {
                    continue; // the original belongs to the developer
                }
                for s in t.suggestions.iter().flatten() {
                    let pt = pe.texts.entry(code.clone()).or_default();
                    let list = pt.suggestions.get_or_insert_with(Vec::new);
                    if !list.iter().any(|x| x.by == s.by && x.text == s.text && x.context == s.context) {
                        list.push(s.clone());
                        r.suggestions += 1;
                    }
                }
                if inc.purpose == Purpose::Review || t.text.is_empty() {
                    continue;
                }
                let cur = pe.texts.get(code);
                if cur.is_some_and(|c| same(c, t)) {
                    continue;
                }
                let mut t = t.clone();
                t.suggestions = None;
                changes.entry((k.clone(), code.clone())).or_default().push(t);
            }
        }
    }
    for ((k, code), mut opts) in changes {
        opts.dedup_by(|a, b| same(a, b));
        let mut distinct: Vec<Text> = vec![];
        for o in opts {
            if !distinct.iter().any(|d| same(d, &o)) {
                distinct.push(o);
            }
        }
        let pe = project.entries.get_mut(&k).unwrap();
        let cur = pe.texts.get(&code).cloned();
        // someone else already translated this line differently: the developer decides
        let other_author = cur.as_ref().is_some_and(|c| !c.text.is_empty() && c.by.is_some() && distinct.iter().any(|d| d.by != c.by));
        if distinct.len() == 1 && !other_author {
            let mut t = distinct.pop().unwrap();
            t.suggestions = cur.and_then(|c| c.suggestions);
            pe.texts.insert(code, t);
            r.applied += 1;
        } else {
            r.conflicts.push(Conflict { key: k, language: code, current: cur, options: distinct });
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Suggestion};

    fn text(t: &str, by: &str) -> Text {
        Text { text: t.into(), by: Some(by.into()).filter(|b: &String| !b.is_empty()), ..Default::default() }
    }

    fn project() -> Pack {
        let mut p = Pack::new("G", "en");
        for k in ["menu", "talk1", "talk2", "done"] {
            let mut e = Entry::default();
            e.texts.insert("en".into(), text(k, ""));
            p.entries.insert(k.into(), e);
        }
        p.entries.get_mut("done").unwrap().texts.insert("fr".into(), text("Fini", "Ana"));
        p
    }

    fn returned(p: &Pack, by: &str, texts: &[(&str, &str)], purpose: Purpose) -> Pack {
        let mut x = p.subset(&["en".into(), "fr".into()], &[]);
        x.purpose = purpose;
        x.author = Some(by.into());
        for (k, t) in texts {
            let e = x.entries.get_mut(*k).unwrap();
            if purpose == Purpose::Review {
                e.texts.entry("fr".into()).or_default().suggestions = Some(vec![Suggestion { by: Some(by.into()), text: t.to_string(), reason: Some("typo".into()), ..Default::default() }]);
            } else {
                e.texts.insert("fr".into(), text(t, by));
            }
        }
        x
    }

    #[test]
    fn two_translators_one_menus_one_dialogue() {
        let mut p = project();
        let menus = returned(&p, "Ana", &[("menu", "Menu")], Purpose::Translation);
        let talk = returned(&p, "Bia", &[("talk1", "Salut"), ("talk2", "Ça va ?")], Purpose::Translation);
        let r = merge(&mut p, &[("a".into(), menus), ("b".into(), talk)]);
        assert_eq!((r.applied, r.conflicts.len()), (3, 0));
        assert_eq!(p.entries["talk2"].texts["fr"].by.as_deref(), Some("Bia"));
    }

    #[test]
    fn same_line_two_ways_is_a_conflict() {
        let mut p = project();
        let a = returned(&p, "Ana", &[("menu", "Menu")], Purpose::Translation);
        let b = returned(&p, "Bia", &[("menu", "Carte"), ("done", "Terminé")], Purpose::Translation);
        let same_as_a = returned(&p, "Caio", &[("menu", "Menu")], Purpose::Translation);
        let r = merge(&mut p, &[("a".into(), a), ("b".into(), b), ("c".into(), same_as_a)]);
        let keys: Vec<_> = r.conflicts.iter().map(|c| (c.key.as_str(), c.options.len())).collect();
        assert_eq!(keys, [("menu", 2), ("done", 1)], "Ana already translated \"done\": Bia's version is not applied silently");
        assert!(p.entries["menu"].texts.get("fr").is_none(), "nothing applied for a conflict");
        assert_eq!(p.entries["done"].texts["fr"].text, "Fini");
    }

    #[test]
    fn reviews_add_suggestions_and_strangers_are_refused() {
        let mut p = project();
        let rev = returned(&p, "Rui", &[("done", "Terminé")], Purpose::Review);
        let mut other = Pack::new("Other", "en");
        other.entries = p.entries.clone();
        let r = merge(&mut p, &[("rev".into(), rev.clone()), ("rev again".into(), rev), ("x".into(), other)]);
        assert_eq!((r.applied, r.suggestions), (0, 1), "the same suggestion twice counts once");
        assert_eq!(p.entries["done"].texts["fr"].text, "Fini");
        assert_eq!(p.entries["done"].texts["fr"].suggestions.as_ref().unwrap()[0].text, "Terminé");
        assert!(r.files[2].error.as_deref().unwrap().contains("another project"));
    }
}
