//! A small native, click-through, non-activating overlay. No GPU surface or focus stealing.
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub struct Overlay {
    hwnd: HWND,
    last: String,
    visible: bool,
    placement: Option<(i32, i32, i32, i32)>,
    opacity: u8,
}
impl Overlay {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("PortableJoyModeOverlay");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&wc) == 0 {
                return Err("Cannot register overlay window".into());
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                class.as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                180,
                44,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err("Cannot create overlay window".into());
            }
            if SetLayeredWindowAttributes(hwnd, 0, 235, LWA_ALPHA) == 0 {
                DestroyWindow(hwnd);
                return Err("Cannot configure overlay transparency".into());
            }
            Ok(Self {
                hwnd,
                last: String::new(),
                visible: false,
                placement: None,
                opacity: 92,
            })
        }
    }
    pub fn update(
        &mut self,
        text: Option<&str>,
        corner: u8,
        scale: u16,
        margin_x: u16,
        margin_y: u16,
        absolute: Option<[i32; 2]>,
        opacity: u8,
    ) {
        unsafe {
            if let Some(text) = text {
                if self.opacity != opacity {
                    if SetLayeredWindowAttributes(
                        self.hwnd,
                        0,
                        (255 * u16::from(opacity) / 100) as u8,
                        LWA_ALPHA,
                    ) == 0
                    {
                        return;
                    }
                    self.opacity = opacity;
                }
                if self.last != text {
                    self.last = text.into();
                    SetWindowTextW(self.hwnd, wide(text).as_ptr());
                    InvalidateRect(self.hwnd, null(), 1);
                }
                let mut area: RECT = std::mem::zeroed();
                if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0)
                    == 0
                {
                    return;
                }
                let w = 190 * i32::from(scale) / 100;
                let h = 44 * i32::from(scale) / 100;
                let dx = i32::from(margin_x);
                let dy = i32::from(margin_y);
                let (x, y) = if let Some([x, y]) = absolute {
                    (x, y)
                } else {
                    (
                        if corner % 2 == 0 {
                            area.left + dx
                        } else {
                            area.right - w - dx
                        },
                        if corner < 2 {
                            area.top + dy
                        } else {
                            area.bottom - h - dy
                        },
                    )
                };
                let x = x.clamp(area.left, (area.right - w).max(area.left));
                let y = y.clamp(area.top, (area.bottom - h).max(area.top));
                if !self.visible || self.placement != Some((x, y, w, h)) {
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        x,
                        y,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                    InvalidateRect(self.hwnd, null(), 1);
                    self.placement = Some((x, y, w, h));
                    self.visible = true;
                }
            } else if self.visible {
                ShowWindow(self.hwnd, SW_HIDE);
                self.visible = false;
            }
        }
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rect);
                let brush = CreateSolidBrush(0x00231b17);
                FillRect(dc, &rect, brush);
                DeleteObject(brush);
                let mut text = [0u16; 128];
                let len = GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32);
                let size = ((rect.bottom - rect.top) * 42 / 100)
                    .min((rect.right - rect.left) * 16 / (len.max(1) * 10))
                    .max(8);
                let font = CreateFontW(
                    -size,
                    0,
                    0,
                    0,
                    FW_SEMIBOLD as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32,
                    CLEARTYPE_QUALITY as u32,
                    DEFAULT_PITCH as u32,
                    wide("Segoe UI").as_ptr(),
                );
                let previous = SelectObject(dc, font);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0x00f4efe9);
                if len > 0 {
                    DrawTextW(
                        dc,
                        text.as_ptr(),
                        len,
                        &mut rect,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
                SelectObject(dc, previous);
                DeleteObject(font);
                EndPaint(hwnd, &paint);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
