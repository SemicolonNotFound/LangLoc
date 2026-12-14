//! Command line, for scripts and CI:
//!   cargo run --example convert -- import <game file or folder> <project.langloc> [original language] [languages...]
//!   cargo run --example convert -- export <project.langloc> <folder>
//! Import takes the app's guesses for everything not given (all languages found, columns as detected).
use langloc_core::{Options, Pack};
use std::path::Path;

fn import(a: &[String]) -> Result<(), String> {
    let s = langloc_core::scan(Path::new(&a[1]))?;
    let source = a.get(3).cloned().or(s.source.clone()).ok_or("say the original language")?;
    let languages = if a.len() > 4 { a[4..].to_vec() } else { s.languages.iter().filter(|c| **c != source).cloned().collect() };
    let o = Options { source, languages, language: s.language.clone(), mapping: s.mapping.clone() };
    langloc_core::import(&s.file, &o)?.save(Path::new(&a[2]))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.first().map(String::as_str) {
        Some("import") if a.len() >= 3 => import(&a),
        Some("export") if a.len() == 3 => Pack::load(Path::new(&a[1])).and_then(|p| langloc_core::export(&p, Path::new(&a[2]))),
        _ => Err("usage: convert import <file or folder> <file.langloc> [original language] [languages...] | export <file.langloc> <folder>".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
