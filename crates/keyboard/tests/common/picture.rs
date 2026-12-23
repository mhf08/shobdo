//! Pictures of windows, for tests.
#![allow(dead_code)] // each user needs a part of it

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

/// What a window looks like, 4 bytes per pixel, bottom row first.
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl Picture {
    pub fn of(window: HWND) -> Picture {
        const EVEN_IF_DRAWN_BY_THE_GRAPHICS_CARD: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);
        unsafe {
            let mut r = RECT::default();
            GetWindowRect(window, &mut r).unwrap();
            let (width, height) = (r.right - r.left, r.bottom - r.top);
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let old = SelectObject(dc, bitmap.into());
            let _ = PrintWindow(window, dc, EVEN_IF_DRAWN_BY_THE_GRAPHICS_CARD);
            SelectObject(dc, old);
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: width, biHeight: height, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            GetDIBits(dc, bitmap, 0, height as u32, Some(pixels.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            Picture { width, height, pixels }
        }
    }

    /// The colour at x, y, counted from the top left.
    pub fn color(&self, x: i32, y: i32) -> COLORREF {
        let i = (((self.height - 1 - y) * self.width + x) * 4) as usize;
        COLORREF(self.pixels[i + 2] as u32 | (self.pixels[i + 1] as u32) << 8 | (self.pixels[i] as u32) << 16)
    }

    pub fn save(&self, path: &str) {
        let mut file = b"BM".to_vec();
        let size = self.pixels.len() as u32;
        for n in [54 + size, 0, 54, 40, self.width as u32, self.height as u32, 1 | 32 << 16, 0, size, 0, 0, 0, 0] {
            file.extend(n.to_le_bytes());
        }
        file.extend(&self.pixels);
        std::fs::write(path, file).unwrap();
    }

    /// The columns where two pictures of the same size differ.
    pub fn different_columns(&self, other: &Picture) -> Vec<i32> {
        assert_eq!((self.width, self.height), (other.width, other.height));
        let differs = |x: i32| {
            (0..self.height).any(|y| {
                let i = ((y * self.width + x) * 4) as usize;
                self.pixels[i..i + 3] != other.pixels[i..i + 3]
            })
        };
        (0..self.width).filter(|x| differs(*x)).collect()
    }
}
