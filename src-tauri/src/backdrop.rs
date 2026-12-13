//! Windows 11 acrylic backdrop and rounded corners through DWM.
//! Returns false on older builds so the UI falls back to a near-opaque surface.

#[cfg(windows)]
pub fn apply(hwnd: isize) -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
    use windows_sys::Win32::UI::Controls::MARGINS;

    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMWCP_ROUND: i32 = 2;
    const DWMSBT_TRANSIENTWINDOW: i32 = 3; // acrylic

    let hwnd = hwnd as *mut c_void;
    unsafe {
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const i32 as *const c_void,
            4,
        );
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        DwmExtendFrameIntoClientArea(hwnd, &margins);
        let kind = DWMSBT_TRANSIENTWINDOW;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &kind as *const i32 as *const c_void,
            4,
        ) == 0
    }
}

#[cfg(not(windows))]
pub fn apply(_hwnd: isize) -> bool {
    false
}
