// The window is the HTML in ../ui; this file only reads and writes files for it.
use langloc_core::merge::Report;
use langloc_core::{Options, Pack, Scan};
use std::path::Path;

#[tauri::command]
fn open_pack(path: String) -> Result<Pack, String> {
    Pack::load(Path::new(&path))
}

#[tauri::command]
fn save_pack(path: String, pack: Pack) -> Result<(), String> {
    pack.save(Path::new(&path))
}

/// What a game file or folder holds, before importing.
#[tauri::command]
fn scan(path: String) -> Result<Scan, String> {
    langloc_core::scan(Path::new(&path))
}

#[tauri::command]
fn import(path: String, options: Options) -> Result<Pack, String> {
    langloc_core::import(Path::new(&path), &options)
}

#[tauri::command]
fn export_pack(pack: Pack, path: String) -> Result<(), String> {
    langloc_core::export(&pack, Path::new(&path))
}

/// The part of the project to send to a translator or reviewer.
#[tauri::command]
fn subset(pack: Pack, languages: Vec<String>, categories: Vec<String>) -> Pack {
    pack.subset(&languages, &categories)
}

/// Keeps a copy of a published version next to the project, in its history folder.
#[tauri::command]
fn keep_version(path: String, pack: Pack) -> Result<(), String> {
    pack.keep_version(Path::new(&path))
}

#[derive(serde::Serialize)]
struct Merged {
    pack: Pack,
    report: Report,
}

/// Brings in files sent back by translators and reviewers. Nothing is saved: the window shows the result first.
#[tauri::command]
fn merge(pack: Pack, files: Vec<String>) -> Result<Merged, String> {
    let mut incoming = vec![];
    for f in &files {
        let name = Path::new(f).file_name().unwrap_or_default().to_string_lossy().to_string();
        incoming.push((name, Pack::load(Path::new(f))?));
    }
    let mut pack = pack;
    let report = langloc_core::merge::merge(&mut pack, &incoming);
    Ok(Merged { pack, report })
}

/// The file the app was opened with (double click on a .langloc).
#[tauri::command]
fn startup_file() -> Option<String> {
    std::env::args().nth(1).filter(|a| a.to_lowercase().ends_with(".langloc"))
}

#[tauri::command]
fn file_types() -> Vec<&'static str> {
    langloc_core::FILE_TYPES.to_vec()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![open_pack, save_pack, scan, import, export_pack, subset, keep_version, merge, startup_file, file_types])
        .run(tauri::generate_context!())
        .expect("error while running LangLoc");
}
