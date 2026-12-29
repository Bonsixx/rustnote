use crate::export;
use crate::model::{Document, Element};
use crate::pdf_bg;
use crate::render::render_page_pixmap;
use std::path::PathBuf;
use std::process::Command;

/// Open a temporary vector PDF of the selected pages in the default system viewer for preview/print.
pub fn open_print_preview_pdf(doc: &Document, page_indices: &[usize]) -> Result<PathBuf, String> {
    if page_indices.is_empty() {
        return Err("Nessuna pagina selezionata per la stampa".to_string());
    }
    let out_path = std::env::temp_dir().join("rustnote_print_preview.pdf");
    export::export_pdf_pages(doc, page_indices, &out_path)?;
    let path_str = out_path.to_string_lossy().to_string();
    Command::new("cmd")
        .args(["/C", "start", "", &path_str])
        .spawn()
        .map_err(|e| format!("Impossibile aprire l'anteprima PDF: {e}"))?;
    Ok(out_path)
}

#[cfg(target_os = "windows")]
pub fn print_native_dialog(
    doc: &Document,
    page_indices: &[usize],
    dpi: u32,
) -> Result<bool, String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateFontW, DeleteDC, DeleteObject, GetDeviceCaps, SelectObject, SetBkMode, SetTextColor,
        StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HORZRES,
        LOGPIXELSX, SRCCOPY, TRANSPARENT, VERTRES,
    };
    use windows_sys::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        PrintDlgW, PD_NOSELECTION, PD_PAGENUMS, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE,
        PRINTDLGW,
    };

    if page_indices.is_empty() {
        return Err("Nessuna pagina selezionata per la stampa".to_string());
    }

    let count = page_indices.len().min(u16::MAX as usize) as u16;
    unsafe {
        let mut pd: PRINTDLGW = std::mem::zeroed();
        pd.lStructSize = std::mem::size_of::<PRINTDLGW>() as u32;
        pd.Flags = PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE;
        pd.nMinPage = 1;
        pd.nMaxPage = count;
        pd.nFromPage = 1;
        pd.nToPage = count;
        pd.nCopies = 1;

        let ok = PrintDlgW(&mut pd);
        if ok == 0 {
            if !pd.hDevMode.is_null() {
                GlobalFree(pd.hDevMode);
            }
            if !pd.hDevNames.is_null() {
                GlobalFree(pd.hDevNames);
            }
            return Ok(false);
        }

        let hdc = pd.hDC;
        if hdc.is_null() {
            if !pd.hDevMode.is_null() {
                GlobalFree(pd.hDevMode);
            }
            if !pd.hDevNames.is_null() {
                GlobalFree(pd.hDevNames);
            }
            return Err("Impossibile ottenere il contesto di stampa (HDC)".to_string());
        }

        let selected: Vec<usize> = if (pd.Flags & PD_PAGENUMS) != 0 {
            let from = (pd.nFromPage.max(1) as usize).saturating_sub(1);
            let to = (pd.nToPage.max(pd.nFromPage) as usize)
                .min(page_indices.len())
                .saturating_sub(1);
            page_indices[from..=to].to_vec()
        } else {
            page_indices.to_vec()
        };

        let doc_title = doc
            .filename
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Rustnote Documento");
        let mut doc_name_w: Vec<u16> = doc_title.encode_utf16().chain(Some(0)).collect();
        let di = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: doc_name_w.as_mut_ptr(),
            lpszOutput: null(),
            lpszDatatype: null(),
            fwType: 0,
        };

        let job_id = StartDocW(hdc, &di);
        if job_id <= 0 {
            DeleteDC(hdc);
            if !pd.hDevMode.is_null() {
                GlobalFree(pd.hDevMode);
            }
            if !pd.hDevNames.is_null() {
                GlobalFree(pd.hDevNames);
            }
            return Err("StartDocW fallito: verifica la stampante selezionata".to_string());
        }

        let dev_w = GetDeviceCaps(hdc, HORZRES as i32).max(1);
        let dev_h = GetDeviceCaps(hdc, VERTRES as i32).max(1);
        let _dev_dpi = GetDeviceCaps(hdc, LOGPIXELSX as i32).max(72);
        let render_scale = (dpi as f32 / 72.0).clamp(1.0, 4.5);

        let font_name_w: Vec<u16> = "Arial".encode_utf16().chain(Some(0)).collect();

        for &pidx in &selected {
            let Some(page) = doc.pages.get(pidx) else {
                continue;
            };
            if StartPage(hdc) <= 0 {
                continue;
            }
            let pdf_path = pdf_bg::resolve_pdf_path(doc, page);
            if let Some(pm) = render_page_pixmap(page, render_scale, pdf_path.as_deref()) {
                let pw = pm.width() as i32;
                let ph = pm.height() as i32;
                let src = pm.data();
                // Convert premultiplied RGBA -> straight BGRA for 32-bit BI_RGB DIB (top-down)
                let mut bgra = Vec::with_capacity(src.len());
                for chunk in src.chunks_exact(4) {
                    let a = chunk[3];
                    let (r, g, b) = if a == 0 {
                        (255u8, 255u8, 255u8)
                    } else if a == 255 {
                        (chunk[0], chunk[1], chunk[2])
                    } else {
                        let r = ((chunk[0] as u16 * 255) / a as u16).min(255) as u8;
                        let g = ((chunk[1] as u16 * 255) / a as u16).min(255) as u8;
                        let b = ((chunk[2] as u16 * 255) / a as u16).min(255) as u8;
                        (r, g, b)
                    };
                    bgra.push(b);
                    bgra.push(g);
                    bgra.push(r);
                    bgra.push(255);
                }

                // Preserve page aspect ratio centered on printable area
                let scale_x = dev_w as f64 / page.width.max(1.0);
                let scale_y = dev_h as f64 / page.height.max(1.0);
                let fit = scale_x.min(scale_y);
                let dest_w = (page.width * fit).round().max(1.0) as i32;
                let dest_h = (page.height * fit).round().max(1.0) as i32;
                let dest_x = (dev_w - dest_w) / 2;
                let dest_y = (dev_h - dest_h) / 2;

                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: pw,
                        biHeight: -ph, // top-down DIB
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [std::mem::zeroed(); 1],
                };

                StretchDIBits(
                    hdc,
                    dest_x,
                    dest_y,
                    dest_w,
                    dest_h,
                    0,
                    0,
                    pw,
                    ph,
                    bgra.as_ptr() as *const c_void,
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );

                // Overlay text elements via GDI for crisp vector printing
                SetBkMode(hdc, TRANSPARENT as i32);
                for layer in &page.layers {
                    if !layer.visible {
                        continue;
                    }
                    for elem in &layer.elements {
                        if let Element::Text(t) = elem {
                            let font_h = -((t.size * fit).round().max(1.0) as i32);
                            let hfont = CreateFontW(
                                font_h,
                                0,
                                0,
                                0,
                                400,
                                0,
                                0,
                                0,
                                1,
                                0,
                                0,
                                0,
                                0,
                                font_name_w.as_ptr(),
                            );
                            let old_font = if !hfont.is_null() {
                                SelectObject(hdc, hfont as *mut c_void)
                            } else {
                                null_mut()
                            };
                            let colorref = (t.color.r as u32)
                                | ((t.color.g as u32) << 8)
                                | ((t.color.b as u32) << 16);
                            SetTextColor(hdc, colorref);

                            let line_h = t.size * 1.25 * fit;
                            let tx = dest_x + (t.x * fit).round() as i32;
                            for (li, line) in t.text.lines().enumerate() {
                                let ty = dest_y + ((t.y * fit) + li as f64 * line_h).round() as i32;
                                let utf16: Vec<u16> = line.encode_utf16().collect();
                                if !utf16.is_empty() {
                                    windows_sys::Win32::Graphics::Gdi::TextOutW(
                                        hdc,
                                        tx,
                                        ty,
                                        utf16.as_ptr(),
                                        utf16.len() as i32,
                                    );
                                }
                            }

                            if !old_font.is_null() {
                                SelectObject(hdc, old_font);
                            }
                            if !hfont.is_null() {
                                DeleteObject(hfont as *mut c_void);
                            }
                        }
                    }
                }
            }
            EndPage(hdc);
        }

        EndDoc(hdc);
        DeleteDC(hdc);
        if !pd.hDevMode.is_null() {
            GlobalFree(pd.hDevMode);
        }
        if !pd.hDevNames.is_null() {
            GlobalFree(pd.hDevNames);
        }
        Ok(true)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn print_native_dialog(
    _doc: &Document,
    _page_indices: &[usize],
    _dpi: u32,
) -> Result<bool, String> {
    Err("La stampa nativa Windows è disponibile solo su Windows".to_string())
}
