use crate::model::{Background, Document, Page};
use libloading::Library;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::{Mutex, OnceLock};

const FPDF_BITMAP_BGRA: c_int = 4;
const FPDF_ANNOT: c_int = 0x01;
const FPDF_LCD_TEXT: c_int = 0x02;
const MAX_OPEN_PDFS: usize = 8;

type FpdfInitLibraryFn = unsafe extern "C" fn();
type FpdfLoadMemDocumentFn =
    unsafe extern "C" fn(*const c_void, c_int, *const c_char) -> *mut c_void;
type FpdfCloseDocumentFn = unsafe extern "C" fn(*mut c_void);
type FpdfGetPageCountFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type FpdfLoadPageFn = unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_void;
type FpdfClosePageFn = unsafe extern "C" fn(*mut c_void);
type FpdfGetPageDimFn = unsafe extern "C" fn(*mut c_void) -> f64;
type FpdfBitmapCreateExFn =
    unsafe extern "C" fn(c_int, c_int, c_int, *mut c_void, c_int) -> *mut c_void;
type FpdfBitmapFillRectFn =
    unsafe extern "C" fn(*mut c_void, c_int, c_int, c_int, c_int, u32);
type FpdfRenderPageBitmapFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, c_int, c_int, c_int, c_int, c_int);
type FpdfBitmapDestroyFn = unsafe extern "C" fn(*mut c_void);

struct PdfiumApi {
    _lib: Library,
    load_mem_document: FpdfLoadMemDocumentFn,
    close_document: FpdfCloseDocumentFn,
    get_page_count: FpdfGetPageCountFn,
    load_page: FpdfLoadPageFn,
    close_page: FpdfClosePageFn,
    get_page_width: FpdfGetPageDimFn,
    get_page_height: FpdfGetPageDimFn,
    bitmap_create_ex: FpdfBitmapCreateExFn,
    bitmap_fill_rect: FpdfBitmapFillRectFn,
    render_page_bitmap: FpdfRenderPageBitmapFn,
    bitmap_destroy: FpdfBitmapDestroyFn,
}

struct OpenPdf {
    /// Backing memory buffer MUST stay alive while `doc_handle` is open.
    _bytes: Box<[u8]>,
    doc_handle: *mut c_void,
    close_fn: FpdfCloseDocumentFn,
    last_used: u64,
}

// PDFium calls are serialized behind `Mutex<PdfiumRuntime>`.
unsafe impl Send for OpenPdf {}

impl Drop for OpenPdf {
    fn drop(&mut self) {
        if !self.doc_handle.is_null() {
            unsafe {
                (self.close_fn)(self.doc_handle);
            }
            self.doc_handle = std::ptr::null_mut();
        }
    }
}

struct PdfiumRuntime {
    api: PdfiumApi,
    cache: HashMap<PathBuf, OpenPdf>,
    tick: u64,
}

unsafe impl Send for PdfiumRuntime {}

static PDFIUM: OnceLock<Result<Mutex<PdfiumRuntime>, String>> = OnceLock::new();

fn find_pdfium_dll() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("pdfium.dll"));
            candidates.push(dir.join("assets").join("pdfium.dll"));
            if let Some(p1) = dir.parent() {
                candidates.push(p1.join("pdfium.dll"));
                if let Some(p2) = p1.parent() {
                    candidates.push(p2.join("assets").join("pdfium.dll"));
                }
            }
        }
    }
    candidates.push(PathBuf::from("pdfium.dll"));
    candidates.push(PathBuf::from("assets").join("pdfium.dll"));
    if let Some(manifest) = option_env!("CARGO_MANIFEST_DIR") {
        candidates.push(PathBuf::from(manifest).join("assets").join("pdfium.dll"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn load_runtime() -> Result<Mutex<PdfiumRuntime>, String> {
    let dll_path = find_pdfium_dll()
        .ok_or_else(|| "pdfium.dll non trovata accanto all'eseguibile o in assets\\".to_string())?;
    unsafe {
        let lib = Library::new(&dll_path)
            .map_err(|e| format!("Impossibile caricare {}: {e}", dll_path.display()))?;

        let init: FpdfInitLibraryFn = *lib
            .get(b"FPDF_InitLibrary\0")
            .map_err(|e| format!("Simbolo FPDF_InitLibrary mancante: {e}"))?;
        let load_mem_document: FpdfLoadMemDocumentFn = *lib
            .get(b"FPDF_LoadMemDocument\0")
            .map_err(|e| format!("Simbolo FPDF_LoadMemDocument mancante: {e}"))?;
        let close_document: FpdfCloseDocumentFn = *lib
            .get(b"FPDF_CloseDocument\0")
            .map_err(|e| format!("Simbolo FPDF_CloseDocument mancante: {e}"))?;
        let get_page_count: FpdfGetPageCountFn = *lib
            .get(b"FPDF_GetPageCount\0")
            .map_err(|e| format!("Simbolo FPDF_GetPageCount mancante: {e}"))?;
        let load_page: FpdfLoadPageFn = *lib
            .get(b"FPDF_LoadPage\0")
            .map_err(|e| format!("Simbolo FPDF_LoadPage mancante: {e}"))?;
        let close_page: FpdfClosePageFn = *lib
            .get(b"FPDF_ClosePage\0")
            .map_err(|e| format!("Simbolo FPDF_ClosePage mancante: {e}"))?;
        let get_page_width: FpdfGetPageDimFn = *lib
            .get(b"FPDF_GetPageWidth\0")
            .map_err(|e| format!("Simbolo FPDF_GetPageWidth mancante: {e}"))?;
        let get_page_height: FpdfGetPageDimFn = *lib
            .get(b"FPDF_GetPageHeight\0")
            .map_err(|e| format!("Simbolo FPDF_GetPageHeight mancante: {e}"))?;
        let bitmap_create_ex: FpdfBitmapCreateExFn = *lib
            .get(b"FPDFBitmap_CreateEx\0")
            .map_err(|e| format!("Simbolo FPDFBitmap_CreateEx mancante: {e}"))?;
        let bitmap_fill_rect: FpdfBitmapFillRectFn = *lib
            .get(b"FPDFBitmap_FillRect\0")
            .map_err(|e| format!("Simbolo FPDFBitmap_FillRect mancante: {e}"))?;
        let render_page_bitmap: FpdfRenderPageBitmapFn = *lib
            .get(b"FPDF_RenderPageBitmap\0")
            .map_err(|e| format!("Simbolo FPDF_RenderPageBitmap mancante: {e}"))?;
        let bitmap_destroy: FpdfBitmapDestroyFn = *lib
            .get(b"FPDFBitmap_Destroy\0")
            .map_err(|e| format!("Simbolo FPDFBitmap_Destroy mancante: {e}"))?;

        init();

        Ok(Mutex::new(PdfiumRuntime {
            api: PdfiumApi {
                _lib: lib,
                load_mem_document,
                close_document,
                get_page_count,
                load_page,
                close_page,
                get_page_width,
                get_page_height,
                bitmap_create_ex,
                bitmap_fill_rect,
                render_page_bitmap,
                bitmap_destroy,
            },
            cache: HashMap::new(),
            tick: 0,
        }))
    }
}

fn with_runtime<T>(f: impl FnOnce(&mut PdfiumRuntime) -> Result<T, String>) -> Result<T, String> {
    let init = PDFIUM.get_or_init(load_runtime);
    let mtx = init.as_ref().map_err(|e| e.clone())?;
    let mut guard = mtx.lock().map_err(|_| "Mutex PDFium corrotto".to_string())?;
    f(&mut guard)
}

impl PdfiumRuntime {
    fn open_or_get(&mut self, path: &Path) -> Result<*mut c_void, String> {
        self.tick = self.tick.wrapping_add(1);
        let key = path.to_path_buf();
        if let Some(entry) = self.cache.get_mut(&key) {
            entry.last_used = self.tick;
            return Ok(entry.doc_handle);
        }

        // Reading bytes in Rust avoids Windows ANSI path issues with accented folders (e.g. Università).
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Impossibile leggere PDF {}: {e}", path.display()))?;
        let boxed = bytes.into_boxed_slice();
        let len_i32 = i32::try_from(boxed.len())
            .map_err(|_| "PDF troppo grande (>2 GB)".to_string())?;

        let handle = unsafe {
            (self.api.load_mem_document)(boxed.as_ptr() as *const c_void, len_i32, null())
        };
        if handle.is_null() {
            return Err(format!(
                "PDFium non è riuscito ad aprire {} (file non valido o protetto da password)",
                path.display()
            ));
        }

        // Evict least-recently-used PDF if cache exceeds cap
        if self.cache.len() >= MAX_OPEN_PDFS {
            if let Some(lru_key) = self
                .cache
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
            {
                self.cache.remove(&lru_key);
            }
        }

        self.cache.insert(
            key,
            OpenPdf {
                _bytes: boxed,
                doc_handle: handle,
                close_fn: self.api.close_document,
                last_used: self.tick,
            },
        );
        Ok(handle)
    }
}

/// Inspect a PDF and return `(width_pt, height_pt)` for every page.
pub fn inspect_pdf(path: &Path) -> Result<Vec<(f64, f64)>, String> {
    with_runtime(|rt| {
        let doc = rt.open_or_get(path)?;
        let count = unsafe { (rt.api.get_page_count)(doc) };
        if count <= 0 {
            return Err("Il PDF non contiene pagine".to_string());
        }
        let mut sizes = Vec::with_capacity(count as usize);
        for i in 0..count {
            let page = unsafe { (rt.api.load_page)(doc, i) };
            if page.is_null() {
                sizes.push((crate::model::A4_WIDTH, crate::model::A4_HEIGHT));
            } else {
                let w = unsafe { (rt.api.get_page_width)(page) }.max(50.0);
                let h = unsafe { (rt.api.get_page_height)(page) }.max(50.0);
                unsafe { (rt.api.close_page)(page) };
                sizes.push((w, h));
            }
        }
        Ok(sizes)
    })
}

/// Render a 0-based PDF page into an opaque straight RGBA buffer (`width_px * height_px * 4`).
pub fn render_pdf_page_rgba(
    path: &Path,
    page_idx_0: usize,
    width_px: u32,
    height_px: u32,
) -> Result<Vec<u8>, String> {
    let w = width_px.max(1) as usize;
    let h = height_px.max(1) as usize;
    let stride = w * 4;
    let mut bgra = vec![0u8; stride * h];

    with_runtime(|rt| {
        let doc = rt.open_or_get(path)?;
        let count = unsafe { (rt.api.get_page_count)(doc) };
        if page_idx_0 as i32 >= count {
            return Err(format!(
                "Pagina PDF {} fuori intervallo (totale {})",
                page_idx_0 + 1,
                count
            ));
        }
        let page = unsafe { (rt.api.load_page)(doc, page_idx_0 as i32) };
        if page.is_null() {
            return Err(format!("Impossibile caricare la pagina PDF {}", page_idx_0 + 1));
        }

        let bmp = unsafe {
            (rt.api.bitmap_create_ex)(
                w as c_int,
                h as c_int,
                FPDF_BITMAP_BGRA,
                bgra.as_mut_ptr() as *mut c_void,
                stride as c_int,
            )
        };
        if bmp.is_null() {
            unsafe { (rt.api.close_page)(page) };
            return Err("FPDFBitmap_CreateEx fallito".to_string());
        }

        unsafe {
            (rt.api.bitmap_fill_rect)(bmp, 0, 0, w as c_int, h as c_int, 0xFFFF_FFFF);
            (rt.api.render_page_bitmap)(
                bmp,
                page,
                0,
                0,
                w as c_int,
                h as c_int,
                0,
                FPDF_ANNOT | FPDF_LCD_TEXT,
            );
            (rt.api.bitmap_destroy)(bmp);
            (rt.api.close_page)(page);
        }
        Ok(())
    })?;

    // Convert BGRA -> opaque RGBA in place
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
        px[3] = 255;
    }
    Ok(bgra)
}

/// Resolve the PDF file path referenced by a page (supports page-level override,
/// Xournal++ attached `.xopp.bg.pdf`, relative paths, and absolute paths).
pub fn resolve_pdf_path(doc: &Document, page: &Page) -> Option<PathBuf> {
    let Background::Pdf {
        domain, filename, ..
    } = &page.background
    else {
        return None;
    };

    let candidate_str = filename.as_deref().or(doc.pdf_bg_path.as_deref());
    let is_attached = domain.as_deref() == Some("attach")
        || (domain.is_none() && doc.pdf_bg_attached);

    if is_attached {
        if let Some(doc_path) = &doc.filename {
            // Xournal++ stores attached PDFs as `<file>.xopp.bg.pdf` or `<stem>.xopp.bg.pdf`
            let mut s = doc_path.as_os_str().to_os_string();
            s.push(".bg.pdf");
            let attached = PathBuf::from(s);
            if attached.is_file() {
                return Some(attached);
            }
            if let Some(parent) = doc_path.parent() {
                if let Some(f) = candidate_str {
                    let p = parent.join(f);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }

    let raw = candidate_str?;
    let p = Path::new(raw);
    if p.is_absolute() && p.is_file() {
        return Some(p.to_path_buf());
    }
    if let Some(doc_path) = &doc.filename {
        if let Some(parent) = doc_path.parent() {
            let rel = parent.join(p);
            if rel.is_file() {
                return Some(rel);
            }
        }
    }
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    None
}
