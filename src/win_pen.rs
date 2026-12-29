//! Native Win32 `WM_POINTER*` hook to read `POINTER_PEN_INFO.penFlags`
//! (eraser / inverted / barrel button) and raw pressure (0..1024),
//! which `winit 0.30` drops when converting Windows Ink events to `Touch`.

pub const PEN_FLAG_BARREL: u32 = 0x0000_0001;
pub const PEN_FLAG_INVERTED: u32 = 0x0000_0002;
pub const PEN_FLAG_ERASER: u32 = 0x0000_0004;

#[derive(Clone, Copy, Debug, Default)]
pub struct PenSnapshot {
    pub hooked: bool,
    pub in_range: bool,
    pub is_eraser: bool,
    pub is_barrel: bool,
    pub pen_flags: u32,
    pub raw_pressure: u32,
    pub has_pressure: bool,
    pub wm_pointer_events: u64,
}

/// Pure helper returning `(is_eraser, is_barrel)` from Win32 `penFlags`.
pub fn decode_pen_flags(pen_flags: u32) -> (bool, bool) {
    let is_eraser = (pen_flags & (PEN_FLAG_ERASER | PEN_FLAG_INVERTED)) != 0;
    let is_barrel = (pen_flags & PEN_FLAG_BARREL) != 0;
    (is_eraser, is_barrel)
}

/// Pure helper detecting eraser devices by Win32 `POINTER_DEVICE_INFO.productString`
/// (e.g. `"hanvonugee ugee device Eraser"` on UGEE S640).
pub fn is_eraser_device_name(name: &str) -> bool {
    name.to_ascii_lowercase().contains("eraser")
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Controls::POINTER_DEVICE_INFO;
    use windows_sys::Win32::UI::Input::Pointer::{
        GetPointerDevice, GetPointerPenInfo, GetPointerType, POINTER_PEN_INFO,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GetMessageExtraInfo, SetWindowLongPtrW, GWLP_WNDPROC, PT_PEN,
        WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCDESTROY, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN,
        WM_POINTERENTER, WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WNDPROC,
    };

    const PEN_MASK_PRESSURE: u32 = 0x0000_0001;
    const MI_WP_SIGNATURE: usize = 0xFF51_5700;
    const SIGNATURE_MASK: usize = 0xFF51_5700;
    const PEN_GRACE_PERIOD: Duration = Duration::from_millis(500);

    #[derive(Default)]
    struct InternalState {
        snapshot: PenSnapshot,
        device_name: String,
        last_pen_event: Option<Instant>,
    }

    static HOOKED_HWND: AtomicIsize = AtomicIsize::new(0);
    static ORIG_WNDPROC: AtomicIsize = AtomicIsize::new(0);
    static STATE: OnceLock<Mutex<InternalState>> = OnceLock::new();

    fn state() -> &'static Mutex<InternalState> {
        STATE.get_or_init(|| Mutex::new(InternalState::default()))
    }

    fn query_device_name(device: HANDLE) -> String {
        if device.is_null() {
            return String::new();
        }
        let mut dev_info: POINTER_DEVICE_INFO = unsafe { std::mem::zeroed() };
        if unsafe { GetPointerDevice(device, &mut dev_info) } != 0 {
            let len = dev_info
                .productString
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(dev_info.productString.len());
            String::from_utf16_lossy(&dev_info.productString[..len])
        } else {
            String::new()
        }
    }

    pub fn ensure_installed(frame: &eframe::Frame) {
        if HOOKED_HWND.load(Ordering::Acquire) != 0 {
            return;
        }
        let Ok(wh) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = wh.as_raw() else {
            return;
        };
        let hwnd = win32.hwnd.get() as HWND;
        if hwnd.is_null() {
            return;
        }
        unsafe {
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, pen_wnd_proc as *const () as isize);
            if prev != 0 {
                ORIG_WNDPROC.store(prev, Ordering::Release);
                HOOKED_HWND.store(hwnd as isize, Ordering::Release);
                if let Ok(mut s) = state().lock() {
                    s.snapshot.hooked = true;
                }
            }
        }
    }

    pub fn snapshot() -> PenSnapshot {
        state().lock().map(|s| s.snapshot).unwrap_or_default()
    }

    pub fn device_name() -> String {
        state()
            .lock()
            .map(|s| s.device_name.clone())
            .unwrap_or_default()
    }

    unsafe extern "system" fn pen_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_POINTERENTER | WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
                let pointer_id = (wparam & 0xFFFF) as u32;
                let mut ptype = 0i32;
                if unsafe { GetPointerType(pointer_id, &mut ptype) } != 0 && ptype == PT_PEN {
                    let mut pen_info: POINTER_PEN_INFO = unsafe { std::mem::zeroed() };
                    if unsafe { GetPointerPenInfo(pointer_id, &mut pen_info) } != 0 {
                        let (flag_eraser, is_barrel) = decode_pen_flags(pen_info.penFlags);
                        let dev_name = query_device_name(pen_info.pointerInfo.sourceDevice);
                        let is_eraser = flag_eraser || is_eraser_device_name(&dev_name);
                        if let Ok(mut s) = state().lock() {
                            s.last_pen_event = Some(Instant::now());
                            if !dev_name.is_empty() {
                                s.device_name = dev_name;
                            }
                            s.snapshot.wm_pointer_events =
                                s.snapshot.wm_pointer_events.wrapping_add(1);
                            s.snapshot.in_range = true;
                            s.snapshot.pen_flags = pen_info.penFlags;
                            s.snapshot.is_eraser = is_eraser;
                            s.snapshot.is_barrel = is_barrel;
                            if (pen_info.penMask & PEN_MASK_PRESSURE) != 0 {
                                s.snapshot.raw_pressure = pen_info.pressure;
                                s.snapshot.has_pressure = true;
                            }
                        }
                    }
                }
            }
            WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED => {
                if let Ok(mut s) = state().lock() {
                    s.snapshot.in_range = false;
                }
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE => {
                let extra = unsafe { GetMessageExtraInfo() } as usize;
                // Only clear eraser state on real physical mouse input, not Windows Ink emulation,
                // and respect a 500 ms grace period after the last WM_POINTER pen event.
                if (extra & SIGNATURE_MASK) != MI_WP_SIGNATURE {
                    if let Ok(mut s) = state().lock() {
                        let grace_expired = s
                            .last_pen_event
                            .is_none_or(|t| t.elapsed() >= PEN_GRACE_PERIOD);
                        if grace_expired && (s.snapshot.is_eraser || s.snapshot.in_range) {
                            s.snapshot.is_eraser = false;
                            s.snapshot.is_barrel = false;
                            s.snapshot.in_range = false;
                        }
                    }
                }
            }
            WM_NCDESTROY => {
                let orig = ORIG_WNDPROC.load(Ordering::Acquire);
                if orig != 0 {
                    unsafe {
                        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig);
                    }
                    ORIG_WNDPROC.store(0, Ordering::Release);
                    HOOKED_HWND.store(0, Ordering::Release);
                    let orig_proc: WNDPROC = unsafe { std::mem::transmute(orig) };
                    return unsafe { CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam) };
                }
            }
            _ => {}
        }

        let orig = ORIG_WNDPROC.load(Ordering::Acquire);
        if orig != 0 {
            let orig_proc: WNDPROC = unsafe { std::mem::transmute(orig) };
            unsafe { CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam) }
        } else {
            0
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;
    pub fn ensure_installed(_frame: &eframe::Frame) {}
    pub fn snapshot() -> PenSnapshot {
        PenSnapshot::default()
    }
    pub fn device_name() -> String {
        String::new()
    }
}

pub use imp::{device_name, ensure_installed, snapshot};
