use crate::model::Document;
use crate::settings::AppSettings;
use crate::xopp;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AutosaveMeta {
    pub tab_id: u64,
    pub title: String,
    pub original_path: Option<String>,
    pub saved_at_unix: u64,
}

#[derive(Clone, Debug)]
pub struct RecoveryEntry {
    pub xopp_path: PathBuf,
    pub meta_path: PathBuf,
    pub title: String,
    pub original_path: Option<String>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn write_autosave_in(dir: &Path, tab_id: u64, doc: &Document) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Errore creazione cartella autosave: {e}"))?;
    let xopp_path = dir.join(format!("tab_{tab_id}.autosave.xopp"));
    let meta_path = dir.join(format!("tab_{tab_id}.meta.json"));

    xopp::save_file(doc, &xopp_path).map_err(|e| format!("Errore autosave xopp: {e}"))?;

    let title = doc
        .filename
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("Senza titolo {tab_id}"));
    let meta = AutosaveMeta {
        tab_id,
        title,
        original_path: doc.filename.as_ref().and_then(|p| p.to_str()).map(|s| s.to_string()),
        saved_at_unix: unix_now(),
    };
    let json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    fs::write(&meta_path, json).map_err(|e| format!("Errore autosave meta: {e}"))?;
    Ok(xopp_path)
}

pub fn write_autosave(tab_id: u64, doc: &Document) -> Result<PathBuf, String> {
    write_autosave_in(&AppSettings::autosave_dir(), tab_id, doc)
}

pub fn clear_autosave_in(dir: &Path, tab_id: u64) {
    let xopp_path = dir.join(format!("tab_{tab_id}.autosave.xopp"));
    let meta_path = dir.join(format!("tab_{tab_id}.meta.json"));
    let _ = fs::remove_file(xopp_path);
    let _ = fs::remove_file(meta_path);
}

pub fn clear_autosave(tab_id: u64) {
    clear_autosave_in(&AppSettings::autosave_dir(), tab_id);
}

pub fn scan_recoveries_in(dir: &Path) -> Vec<RecoveryEntry> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in rd.flatten() {
        let path = item.path();
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !fname.ends_with(".meta.json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(meta) = serde_json::from_str::<AutosaveMeta>(&raw) else {
            continue;
        };
        let xopp_path = dir.join(format!("tab_{}.autosave.xopp", meta.tab_id));
        if !xopp_path.exists() {
            continue;
        }
        entries.push(RecoveryEntry {
            xopp_path,
            meta_path: path,
            title: meta.title,
            original_path: meta.original_path,
        });
    }
    entries.sort_by(|a, b| a.xopp_path.cmp(&b.xopp_path));
    entries
}

pub fn scan_recoveries() -> Vec<RecoveryEntry> {
    scan_recoveries_in(&AppSettings::autosave_dir())
}

pub fn discard_recovery(entry: &RecoveryEntry) {
    let _ = fs::remove_file(&entry.xopp_path);
    let _ = fs::remove_file(&entry.meta_path);
}
