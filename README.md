<div align="center">
  <img src="assets/rustnote_icon.png" alt="Rustnote icon" width="112" />
  <h1>Rustnote</h1>
  <p><strong>A fast, portable, GTK-free Xournal++ alternative written in Rust.</strong></p>
  <p>
    <a href="https://github.com/Bonsixx/rustnote/releases/latest"><img src="https://img.shields.io/github/v/release/Bonsixx/rustnote?style=flat-square&color=d61f3c" alt="Latest Release" /></a>
    <a href="https://github.com/Bonsixx/rustnote/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Bonsixx/rustnote/ci.yml?branch=main&style=flat-square&label=CI" alt="CI" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square" alt="Platform Windows x64" />
    <img src="https://img.shields.io/badge/rust-2024%20edition-orange?style=flat-square" alt="Rust 2024" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

Rustnote is a lightweight Windows handwriting and PDF annotation app built with **Rust**, **egui/eframe**, **tiny-skia**, and **PDFium** — no GTK runtime, no installer, and full lossless `.xopp` round-trip compatibility.

---

## Features

- **Native `.xopp` Compatibility** — Open and save standard Xournal++ `.xopp` files losslessly (plus `.xoj` read support).
- **Multi-Tab Workspace with Per-Tab Tools** — Keep multiple notebooks and PDFs open in one window. Each tab remembers its own active tool (e.g., Pen in tab A, Hand in tab B). Reopen accidentally closed tabs (`Ctrl+Shift+T`, stack of 10), cycle with `←`/`→`, or jump back in from the *Recent Files* card on a blank tab.
- **Crisp PDFium Rendering & Night PDF** — Fast PDF background rendering with `FPDF_LCD_TEXT`, physical-pixel snapping (no scroll blur), and one-key **Night PDF** luminance inversion (`Ctrl+Shift+I`) for dark-mode reading.
- **Windows Ink Stylus Support** — Direct Win32 `WM_POINTER` hook for pressure sensitivity and hardware eraser-tip detection (works with Ugee/Hanvon, Wacom, and Windows Ink pens). The eraser always overrides the active tool — including the Hand tool — so you never accidentally pan while erasing.
- **Zero-Lag Drawing & Instant Dots** — Immediate single-point dot preview and commit, real-time EMA stroke smoothing, and an optional shape recognizer (line, circle, ellipse, rectangle, triangle — **off by default**).
- **Virtual Ruler & Laser Pointer** — Draggable, rotatable ruler with 15° snap and top-edge drawing snap for Pen/Highlighter, plus a temporary fading Laser Pointer (`Ctrl+Shift+K`, 2 s fade, never dirties the document).
- **Images, Selection Handles & Clipboard** — Drag & drop files or images directly onto the window, paste screenshots from clipboard (`Ctrl+V`), resize/rotate selected strokes and images with 4 corner handles + rotation handle (aspect-ratio lock for images).
- **Flexible Page Management & Export** — Sidebar thumbnails with `Ctrl+C`/`Ctrl+V` page copy & paste after the selected page, reorder/delete, **Merge/Append** `.xopp`/`.xoj`/`.pdf` files, **selective page-range PDF export**, PNG directory export, native Windows printing, and autosave.
- **Templates & Layouts** — Plain, Ruled, Graph, Dotted, Lined, **Cornell**, **Hex Grid**, and **Millimeter** paper (round-tripped losslessly in `.xopp`), plus **Green/Black Chalkboard** presets with automatic white pen. Switch between **Portrait/Landscape** and **Single Vertical / Two-Page Spread / Horizontal Row** layouts.
- **10 Themes & 3 Languages** — 6 Dark (`Classic Dark`, `Neo-Tokyo Red`, `Nord Dark`, `Dracula`, `Catppuccin Mocha`, `Tokyo Night`) and 4 Light (`Classic Light`, `Catppuccin Latte`, `Solarized Light`, `Paper Sepia`) themes, localized in **English**, **Italian**, and **Spanish**, with a live **First-Run Setup Wizard**.
- **Smart Zoom & Pan** — Cursor-anchored `Ctrl+Wheel` zoom, center-anchored button/key zoom, and Hand panning restricted to axes where the page actually overflows the viewport.

---

## Comparison

| | **Rustnote** | **Xournal++** | **Rnote** |
| :--- | :---: | :---: | :---: |
| Portable, zero GTK dependencies | Yes (~8 MB exe) | No (GTK3 bundle) | No (GTK4/Libadwaita) |
| Lossless `.xopp` support | Yes | Native | Import only |
| Multi-tab + per-tab active tool | Yes | No | Yes |
| Night PDF smart inversion | Yes | No | No |
| Windows Ink hardware eraser hook | Yes | Partial | Limited |
| Virtual ruler & fading laser pointer | Yes | No | No |
| Selective page-range PDF export | Yes | Basic | No |
| Languages & built-in themes | EN/IT/ES · 10 themes | Many · GTK theme | Many · Adwaita |

---

## Quick Start (Windows Portable)

1. Download **`Rustnote-v0.5.0-windows-x64.zip`** from the [Latest Release](https://github.com/Bonsixx/rustnote/releases/latest).
2. Extract anywhere and run `rustnote.exe`.
3. On first launch, the **Setup Wizard** lets you choose your language, theme, default page orientation, and layout mode.

> **Stylus tip:** Make sure **Windows Ink** is enabled in your tablet driver settings (e.g., Wacom, Huion, XP-Pen, Ugee) so pressure sensitivity and the physical eraser button/tip are reported via `WM_POINTER`.

---

## Build from Source

### Prerequisites
- [Rust](https://rustup.rs/) (edition 2024, stable toolchain)
- **Windows:** MSVC toolchain (default) **or** MinGW-w64 (e.g., `winget install BrechtSanders.WinLibs.POSIX.UCRT` for GNU target & `windres` icon embedding)

### Steps

```powershell
# 1. Fetch the PDFium runtime library (not committed to git)
./scripts/fetch-pdfium.ps1

# 2. Run unit tests (30 tests covering .xopp, PDF export, templates, undo, input)
cargo test --locked

# 3. Build optimized release binary
cargo build --release --locked
```

> If you are using the **MinGW-w64 GNU** toolchain, you can use the helper wrapper `./build.ps1 build --release` (it auto-detects WinLibs/w64devkit and copies `assets/pdfium.dll` next to the compiled executable).
>
> Note: `assets/pdfium.dll` must sit next to `rustnote.exe` at runtime for PDF background rendering and PDF export.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+N` / `Ctrl+T` | New tab |
| `Ctrl+Shift+T` | Reopen last closed tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / Previous tab |
| `←` / `→` | Cycle tabs |
| `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` | Open / Save / Save As |
| `Ctrl+E` / `Ctrl+P` | Export PNG / Print |
| `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) | Undo / Redo |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Smart copy (page or selection) / Cut / Paste (page, selection, or clipboard image) |
| `Ctrl+A` / `Delete` | Select all / Delete selection |
| `Ctrl+Shift+Delete` | Delete current page |
| `Ctrl+D` | Insert page after current |
| `Ctrl+Shift+I` | Toggle Night PDF invert |
| `Ctrl+Shift+K` | Laser Pointer tool |
| `Ctrl+Shift+P` / `E` / `H` / `A` | Pen / Eraser / Highlighter / Hand |
| `Ctrl+Alt+T` | Text tool |
| `Ctrl+Shift+R` / `G` / `O` | Select Rectangle / Region / Object |
| `Ctrl+2`–`8` | Shapes: Rect, Ellipse, Arrow, Double Arrow, Axes, Line, Spline |
| `Ctrl+Wheel` / `Ctrl++` / `Ctrl+-` | Zoom in / out (cursor-anchored on wheel) |
| `Ctrl+Home` / `Ctrl+End` | First / Last page |
| `Ctrl+PgUp` / `Ctrl+PgDn` | Previous / Next page |
| `Ctrl+Shift+PgUp` / `PgDn` | Jump to previous / next annotated page |
| `F9` / `F10` / `F11` / `F12` | Toggle Toolbar / Menubar / Fullscreen / Sidebar |

---

## Project Structure

```text
rustnote/
├── assets/               # Application icon (.png, .ico, .rc)
├── scripts/
│   └── fetch-pdfium.ps1  # Downloads pdfium.dll into assets/
├── .github/workflows/
│   └── ci.yml            # Windows CI: fetch PDFium, test, release build
├── src/
│   ├── main.rs           # Entry point, window setup, icon loading
│   ├── app.rs            # Multi-tab app state, shortcuts, actions
│   ├── canvas.rs         # Drawing, zooming, panning, ruler, laser, selection
│   ├── render.rs         # tiny-skia rendering, PDF layer & Night PDF invert
│   ├── model.rs          # Document, page, layer, stroke, image, templates
│   ├── xopp.rs           # Lossless .xopp / .xoj parser & writer
│   ├── pdf_bg.rs         # Dynamic PDFium loader & cached page rasterizer
│   ├── export.rs         # PDF (range, images, rotation) & PNG export
│   ├── print.rs          # Native Windows GDI printing
│   ├── win_pen.rs        # Win32 WM_POINTER stylus & hardware eraser hook
│   ├── input.rs          # Pointer event handling & debug overlay
│   ├── shape_rec.rs      # Real-time EMA smoothing & optional shape recognizer
│   ├── tools.rs          # Tool state & drawing defaults
│   ├── undo.rs           # Undo/redo command stack
│   ├── autosave.rs       # Periodic autosave & crash recovery
│   ├── settings.rs       # Persistent JSON settings & recent files
│   ├── theme.rs          # 10 built-in dark/light themes
│   ├── i18n.rs           # EN / IT / ES localization
│   ├── tests.rs          # Unit tests
│   └── ui/               # Menubar, toolbar, tabs, sidebar, dialogs, icons
├── build.rs              # Optional Windows icon embedding via windres
├── build.ps1             # Helper script for MinGW-w64 builds
├── Cargo.toml
└── LICENSE
```

---

## License

Licensed under the [MIT License](LICENSE).

PDFium binaries are downloaded separately from [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) and are **not** bundled in this repository (distributed under PDFium's BSD-3-Clause license).
