//! Narrow Win32 helpers for a window without an operating system title bar.
//! The browser draws its own bar, so moving and resizing are handed back to Windows.
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::ReleaseCapture,
        WindowsAndMessaging::{
            HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
            HTTOPRIGHT, IsWindow, PostMessageW, WM_NCLBUTTONDOWN,
        },
    },
};

/// Window edges and corners, numbered so Slint can pass a plain integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
impl Edge {
    pub fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::Left,
            1 => Self::Right,
            2 => Self::Top,
            3 => Self::Bottom,
            4 => Self::TopLeft,
            5 => Self::TopRight,
            6 => Self::BottomLeft,
            7 => Self::BottomRight,
            _ => return None,
        })
    }
    fn hit(self) -> u32 {
        match self {
            Self::Left => HTLEFT,
            Self::Right => HTRIGHT,
            Self::Top => HTTOP,
            Self::Bottom => HTBOTTOM,
            Self::TopLeft => HTTOPLEFT,
            Self::TopRight => HTTOPRIGHT,
            Self::BottomLeft => HTBOTTOMLEFT,
            Self::BottomRight => HTBOTTOMRIGHT,
        }
    }
}

fn start(hwnd: isize, hit: u32) -> bool {
    let hwnd = hwnd as HWND;
    // SAFETY: `hwnd` came from the live Slint window on the UI thread. IsWindow rejects
    // stale handles. ReleaseCapture and PostMessageW take no pointers and own nothing.
    unsafe {
        if IsWindow(hwnd) == 0 {
            return false;
        }
        ReleaseCapture();
        PostMessageW(hwnd, WM_NCLBUTTONDOWN, hit as usize, 0) != 0
    }
}

/// Starts the native move loop, as if the user dragged a title bar.
pub fn begin_move(hwnd: isize) -> bool {
    start(hwnd, HTCAPTION)
}

/// Starts the native resize loop from one edge or corner.
pub fn begin_resize(hwnd: isize, edge: Edge) -> bool {
    start(hwnd, edge.hit())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_codes_are_exact() {
        for code in 0..8 {
            assert!(Edge::from_code(code).is_some());
        }
        assert_eq!(Edge::from_code(8), None);
        assert_eq!(Edge::from_code(-1), None);
    }
    #[test]
    fn stale_handle_is_rejected() {
        assert!(!begin_move(0));
        assert!(!begin_resize(0x7fff_fff0, Edge::Left));
    }
}
