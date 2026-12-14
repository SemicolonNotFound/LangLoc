//! Where each language's file is. Games name them in a few ways:
//! fr.json, app_pt_BR.arb, strings.de.json, _locales/fr/messages.json, locale/fr/LC_MESSAGES/game.po.
//! A layout is a folder plus a pattern with {lang} in it, so the other languages' files can be found and written.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const LANG: &str = "{lang}";

/// A language code: en, pt-BR, pt_BR, zh-Hans, es-419, sr-Latn-RS. The first part must be lowercase,
/// so words like README or Data are not taken for languages.
pub fn is_code(s: &str) -> bool {
    // short words that name folders and files, not languages
    const WORDS: &[&str] = &["app", "res", "src", "dev", "doc", "img", "lib", "bin", "obj", "out", "tmp", "raw", "gui", "old", "new", "all", "art", "ui", "db", "js", "api", "sfx", "bgm", "map", "ost", "fx", "us", "var", "log", "cfg"];
    let mut parts = s.split(['-', '_']);
    let first = parts.next().unwrap_or("");
    if !(2..=3).contains(&first.len()) || !first.bytes().all(|b| b.is_ascii_lowercase()) || WORDS.contains(&first) {
        return false;
    }
    parts.all(|p| {
        let n = p.len();
        (n == 2 && p.bytes().all(|b| b.is_ascii_uppercase()))
            || (n == 3 && p.bytes().all(|b| b.is_ascii_digit()))
            || (n == 4 && p.bytes().all(|b| b.is_ascii_alphabetic()))
            || ((5..=8).contains(&n) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Layout {
    pub dir: PathBuf,
    /// Relative to dir, with '/' between folders and {lang} where the code goes.
    pub pattern: String,
}

impl Layout {
    /// Finds the language code in a file's path. `hint` is the code the file itself declares, when it does.
    pub fn of(file: &Path, hint: Option<&str>) -> Option<(Layout, String)> {
        let name = file.file_name()?.to_string_lossy().to_string();
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (&name[..i], &name[i..]),
            _ => (name.as_str(), ""),
        };
        let parent = file.parent()?;
        // the file may say pt-BR while its name says pt_BR
        let norm = |c: &str| c.to_lowercase().replace('-', "_");
        let ok = |c: &str| hint.map_or(is_code(c), |h| norm(h) == norm(c));
        // the whole name, or the end of it after _ . or -
        if ok(stem) {
            return Some((Layout { dir: parent.into(), pattern: format!("{LANG}{ext}") }, stem.into()));
        }
        for (i, ch) in stem.char_indices() {
            if matches!(ch, '_' | '.' | '-') && ok(&stem[i + 1..]) {
                return Some((Layout { dir: parent.into(), pattern: format!("{}{LANG}{ext}", &stem[..=i]) }, stem[i + 1..].into()));
            }
        }
        // a folder named after the language, one or two levels up
        let mut below = vec![name.clone()];
        let mut dir = parent;
        for _ in 0..2 {
            let d = dir.file_name()?.to_string_lossy().to_string();
            let up = dir.parent()?;
            if ok(&d) {
                below.reverse();
                return Some((Layout { dir: up.into(), pattern: format!("{LANG}/{}", below.join("/")) }, d));
            }
            below.push(d);
            dir = up;
        }
        None
    }

    pub fn path(&self, code: &str) -> PathBuf {
        self.dir.join(self.pattern.replace(LANG, code))
    }

    /// Every language that has a file in this layout, sorted.
    pub fn languages(&self) -> Vec<String> {
        let segs: Vec<&str> = self.pattern.split('/').collect();
        let Some(i) = segs.iter().position(|s| s.contains(LANG)) else { return vec![] };
        let (pre, post) = segs[i].split_once(LANG).unwrap();
        let mut at = self.dir.clone();
        segs[..i].iter().for_each(|s| at.push(s));
        let mut out: Vec<String> = std::fs::read_dir(&at)
            .map(|r| r.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|n| Some(n.strip_prefix(pre)?.strip_suffix(post)?.to_string()))
            .filter(|c| is_code(c) && self.path(c).is_file())
            .collect();
        out.sort();
        out
    }
}

/// Relative path from `dir` to `f`, with '/', for storing in a pack.
pub fn rel(dir: &Path, f: &Path) -> String {
    f.strip_prefix(dir).unwrap_or(f).to_string_lossy().replace('\\', "/")
}

/// Where to write a language that has no file yet: the layout's pattern, or name.<code>.ext next to the original.
pub fn new_file(layout: Option<&Layout>, dir: &Path, source_file: &str, code: &str) -> PathBuf {
    if let Some(l) = layout {
        return Layout { dir: dir.into(), pattern: l.pattern.clone() }.path(code);
    }
    let p = Path::new(source_file);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    dir.join(p.with_file_name(format!("{stem}.{code}{ext}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        for c in ["en", "pt-BR", "pt_BR", "zh-Hans", "es-419", "sr-Latn-RS", "fil"] {
            assert!(is_code(c), "{c}");
        }
        for c in ["README", "Data", "e", "english", "pt-br", "messages", "app", "strings", "LC_MESSAGES"] {
            assert!(!is_code(c), "{c}");
        }
    }

    #[test]
    fn finds_the_code_in_the_path() {
        let l = |p: &str| Layout::of(Path::new(p), None).map(|(l, c)| (l.dir.to_string_lossy().replace('\\', "/"), l.pattern, c));
        assert_eq!(l("g/lang/fr.json"), Some(("g/lang".into(), "{lang}.json".into(), "fr".into())));
        assert_eq!(l("g/l10n/app_pt_BR.arb"), Some(("g/l10n".into(), "app_{lang}.arb".into(), "pt_BR".into())));
        assert_eq!(l("g/strings.de.json"), Some(("g".into(), "strings.{lang}.json".into(), "de".into())));
        assert_eq!(l("ext/_locales/fr/messages.json"), Some(("ext/_locales".into(), "{lang}/messages.json".into(), "fr".into())));
        assert_eq!(l("g/locale/ja/LC_MESSAGES/game.po"), Some(("g/locale".into(), "{lang}/LC_MESSAGES/game.po".into(), "ja".into())));
        assert_eq!(l("g/texts.json"), None);
        let (h, c) = Layout::of(Path::new("g/game_v2.po"), Some("es")).map_or((None, String::new()), |(l, c)| (Some(l), c));
        assert!(h.is_none() && c.is_empty(), "a declared code not in the name is not invented");
    }

    #[test]
    fn lists_the_other_languages() {
        let d = crate::temp_dir("layout");
        for c in ["en", "fr", "pt_BR"] {
            std::fs::create_dir_all(d.join(c)).unwrap();
            std::fs::write(d.join(c).join("messages.json"), "{}").unwrap();
        }
        std::fs::create_dir_all(d.join("images")).unwrap();
        let (l, c) = Layout::of(&d.join("fr").join("messages.json"), None).unwrap();
        assert_eq!(c, "fr");
        assert_eq!(l.languages(), ["en", "fr", "pt_BR"]);
        assert_eq!(new_file(Some(&l), &d, "", "de"), d.join("de/messages.json"));
        assert_eq!(new_file(None, &d, "sub/texts.json", "de"), d.join("sub/texts.de.json"));
    }
}
