//! Window positions exactly as Windows sees them (several screens, different
//! scaling), so that every window comes back where it was.

use crate::model::WinRect;
use std::{ffi::OsString, path::PathBuf};

#[cfg(windows)]
mod imp {
    use super::*;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct Search {
        title: Vec<u16>,
        own: bool,
        hit: HWND,
    }

    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> i32 {
        let s = &mut *(p as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if s.own && pid != GetCurrentProcessId() {
            return 1;
        }
        let mut buf = [0u16; 256];
        // Not GetWindowTextW: it would wait for an answer from hidden windows
        // of the graphics driver, which never comes.
        let n = InternalGetWindowText(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        if buf[..n] == s.title[..] {
            s.hit = h;
            return 0;
        }
        1
    }

    pub fn find(title: &str, own: bool) -> Option<isize> {
        let mut s = Search { title: title.encode_utf16().collect(), own, hit: std::ptr::null_mut() };
        // SAFETY: `s` outlives the call, and `each` only uses it during it.
        unsafe { EnumWindows(Some(each), &mut s as *mut Search as LPARAM) };
        (!s.hit.is_null()).then_some(s.hit as isize)
    }

    pub fn get(h: isize) -> Option<WinRect> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: plain queries; an invalid handle only makes them fail.
        unsafe {
            if GetWindowRect(h as HWND, &mut r) == 0 || IsIconic(h as HWND) != 0 {
                return None;
            }
            Some(WinRect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, max: IsZoomed(h as HWND) != 0 })
        }
    }

    pub fn set(h: isize, r: &WinRect) {
        let rc = RECT { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h };
        // SAFETY: plain calls with valid arguments.
        unsafe {
            // A screen that is no longer connected: keep the default place.
            if r.w < 50 || r.h < 50 || MonitorFromRect(&rc, MONITOR_DEFAULTTONULL).is_null() {
                return;
            }
            SetWindowPos(h as HWND, std::ptr::null_mut(), r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn raise(h: isize) {
        // SAFETY: plain calls; an invalid handle only makes them fail.
        unsafe {
            if IsIconic(h as HWND) != 0 {
                ShowWindow(h as HWND, SW_RESTORE);
            }
            SetForegroundWindow(h as HWND);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn find(_: &str, _: bool) -> Option<isize> {
        None
    }
    pub fn get(_: isize) -> Option<WinRect> {
        None
    }
    pub fn set(_: isize, _: &WinRect) {}
    pub fn raise(_: isize) {}
}

pub use imp::*;

/// Where the boards are kept, and whether that is the place of an installed
/// program: a `data` folder beside the program is used if there is one,
/// otherwise the profile of the user, which updates do not touch.
pub fn data_dir(forced: Option<OsString>, beside: PathBuf, profile: Option<OsString>) -> (PathBuf, bool) {
    match (forced, profile) {
        (Some(d), _) => (d.into(), false),
        (None, Some(p)) if !beside.is_dir() => (PathBuf::from(p).join("Tarkov Wiki Board"), true),
        _ => (beside, false),
    }
}

/// Holds a system-wide name until the program ends.
pub fn announce(name: &str) {
    #[cfg(windows)]
    {
        let n: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: `n` ends with a zero. The handle stays open on purpose.
        unsafe { windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, n.as_ptr()) };
    }
    #[cfg(not(windows))]
    let _ = name;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_folder() {
        let t = std::env::temp_dir().join(format!("twb-dir-{}", std::process::id()));
        let data = t.join("data");
        let _ = std::fs::remove_dir_all(&t);
        let p = || Some(OsString::from("P"));
        assert_eq!(data_dir(None, data.clone(), p()), (PathBuf::from("P").join("Tarkov Wiki Board"), true));
        assert_eq!(data_dir(None, data.clone(), None), (data.clone(), false));
        std::fs::create_dir_all(&data).unwrap();
        assert_eq!(data_dir(None, data.clone(), p()), (data.clone(), false));
        assert_eq!(data_dir(Some("X".into()), data, p()), ("X".into(), false));
        let _ = std::fs::remove_dir_all(&t);
    }
}
