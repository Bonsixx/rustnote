#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autosave;
mod canvas;
mod export;
mod i18n;
mod input;
mod model;
mod pdf_bg;
mod print;
mod render;
mod settings;
mod shape_rec;
mod theme;
mod tools;
mod ui;
mod undo;
mod win_pen;
mod xopp;
#[cfg(test)]
mod tests;

use std::path::Path;

fn load_app_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let bytes = include_bytes!("../assets/rustnote_icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(std::sync::Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // CLI check mode: `rustnote --check <file.xopp>` prints summary stats and exits
    if args.len() >= 3 && args[1] == "--check" {
        let path = Path::new(&args[2]);
        match xopp::load_file(path) {
            Ok(doc) => {
                let s = doc.stats();
                println!(
                    "OK pages={} layers={} strokes={} texts={} images={} raw={} version={}",
                    s.pages, s.layers, s.strokes, s.texts, s.images, s.raw, doc.file_version
                );
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("ERR {e}");
                std::process::exit(1);
            }
        }
    }

    // Optional CLI roundtrip helper: `rustnote --roundtrip <in.xopp> <out.xopp>`
    if args.len() >= 4 && args[1] == "--roundtrip" {
        let src = Path::new(&args[2]);
        let dst = Path::new(&args[3]);
        match xopp::load_file(src).and_then(|d| {
            xopp::save_file(&d, dst)?;
            xopp::load_file(dst)
        }) {
            Ok(doc2) => {
                let s = doc2.stats();
                println!(
                    "ROUNDTRIP OK pages={} layers={} strokes={} texts={} images={} raw={}",
                    s.pages, s.layers, s.strokes, s.texts, s.images, s.raw
                );
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("ERR {e}");
                std::process::exit(1);
            }
        }
    }

    // Optional CLI PDF check helper: `rustnote --check-pdf <file.pdf>`
    if args.len() >= 3 && args[1] == "--check-pdf" {
        let path = Path::new(&args[2]);
        match pdf_bg::inspect_pdf(path) {
            Ok(sizes) => {
                let first = sizes.first().copied().unwrap_or((0.0, 0.0));
                println!(
                    "PDF OK pages={} first={:.1}x{:.1}pt",
                    sizes.len(),
                    first.0,
                    first.1
                );
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("ERR {e}");
                std::process::exit(1);
            }
        }
    }

    let initial_files: Vec<String> = args
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .cloned()
        .collect();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([800.0, 500.0])
        .with_title("Rustnote");
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Rustnote",
        options,
        Box::new(move |cc| Ok(Box::new(app::RustnoteApp::new(cc, initial_files)))),
    )
}
