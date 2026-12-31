//! A picture in memory that Windows can show and write on, and the soft shapes the bubble is made of: Windows' own drawing
//! knows no smooth edges.

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush,
    HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

/// BGRA from the top left, colours times alpha.
pub struct Picture {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    pub width: usize,
    pub height: usize,
}

impl Picture {
    pub fn new(width: usize, height: usize) -> Picture {
        let (width, height) = (width.max(1), height.max(1));
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Below 0: the first row is the top one.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &about, DIB_RGB_COLORS, &mut bits, None, 0).expect("memory for a picture");
            let before = SelectObject(dc, bitmap.into());
            Picture { dc, bitmap, before, bits: bits.cast(), width, height }
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: Windows made this many for us, and they live as long as the bitmap. What it still draws is waited for.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.width * self.height)
        }
    }

    /// Makes it the whole of layered window `window`, its top left at `at`: place and picture change together.
    pub fn show(&self, window: HWND, at: POINT) {
        let size = SIZE { cx: self.width as i32, cy: self.height as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let shown = unsafe { UpdateLayeredWindow(window, None, Some(&at), Some(&size), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA) };
        if let Err(error) = shown {
            eprintln!("a picture was not shown: {error}");
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// `0xRRGGBB` as Windows' drawing takes it.
pub fn gdi(colour: u32) -> COLORREF {
    COLORREF(colour.swap_bytes() >> 8)
}

/// `part` of `to` in `from`, 0 to 1.
pub fn mix(from: u32, to: u32, part: f32) -> u32 {
    let one = |shift: u32| {
        let (a, b) = ((from >> shift & 0xff) as f32, (to >> shift & 0xff) as f32);
        ((a + (b - a) * part).round() as u32) << shift
    };
    one(16) | one(8) | one(0)
}

/// A box with round corners, in pixels: left, top, right, bottom.
#[derive(Clone, Copy)]
pub struct Rounded {
    pub sides: [f32; 4],
    pub radius: f32,
}

impl Rounded {
    /// How far outside of it a place is; below 0 inside.
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let [left, top, right, bottom] = self.sides;
        let r = self.radius;
        let dx = (x - (left + right) / 2.0).abs() - (right - left) / 2.0 + r;
        let dy = (y - (top + bottom) / 2.0).abs() - (bottom - top) / 2.0 + r;
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
    }

    /// Fills it on an opaque picture.
    pub fn fill(&self, picture: &mut Picture, colour: u32) {
        let (width, height) = (picture.width, picture.height);
        let [left, top, right, bottom] = self.sides;
        let pixels = picture.pixels();
        for y in top.max(0.0) as usize..(bottom.ceil() as usize).min(height) {
            for x in left.max(0.0) as usize..(right.ceil() as usize).min(width) {
                let covered = (0.5 - self.distance(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                let pixel = &mut pixels[y * width + x];
                *pixel = mix(*pixel, colour, covered);
            }
        }
    }
}

/// How far outside of the triangle a place is, about; its corners go clockwise as seen on the screen.
fn to_triangle(corners: &[[f32; 2]; 3], x: f32, y: f32) -> f32 {
    (0..3)
        .map(|i| {
            let ([ax, ay], [bx, by]) = (corners[i], corners[(i + 1) % 3]);
            let (dx, dy) = (bx - ax, by - ay);
            ((x - ax) * dy - (y - ay) * dx) / dx.hypot(dy)
        })
        .fold(f32::MIN, f32::max)
}

/// The bubble's body: a box with a tail, a line around it and a shadow below, on nothing.
pub struct Shell {
    pub body: Rounded,
    pub tail: [[f32; 2]; 3],
    pub colour: u32,
    pub line: u32,
    /// How far the shadow reaches, and how dark it is where it begins.
    pub blur: f32,
    pub dark: f32,
}

impl Shell {
    pub fn draw(&self, picture: &mut Picture) {
        let width = picture.width;
        let fall = self.blur * 0.25;
        for (i, pixel) in picture.pixels().iter_mut().enumerate() {
            let (x, y) = ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
            let out = self.body.distance(x, y);
            // Most of it is inside, and there is nothing to work out there.
            if out < -2.0 {
                *pixel = 0xff00_0000 | self.colour;
                continue;
            }
            let out = out.min(to_triangle(&self.tail, x, y));
            let covered = (0.5 - out).clamp(0.0, 1.0);
            let colour = mix(self.colour, self.line, (out + 1.5).clamp(0.0, 1.0));
            let near = (1.0 - self.body.distance(x, y - fall).max(0.0) / (self.blur - fall)).max(0.0);
            let shadow = self.dark * near * near;
            let alpha = covered + shadow * (1.0 - covered);
            *pixel = ((alpha * 255.0) as u32) << 24 | mix(0, colour, covered);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_mix_and_turn_around() {
        assert_eq!(gdi(0x12_34_56).0, 0x56_34_12);
        assert_eq!(mix(0x00_00_00, 0xff_80_10, 1.0), 0xff_80_10);
        assert_eq!(mix(0x00_00_00, 0xff_80_10, 0.5), 0x80_40_08);
    }

    #[test]
    fn a_shell_is_whole_inside_and_nothing_at_its_corners() {
        let mut picture = Picture::new(200, 120);
        let body = Rounded { sides: [30.0, 30.0, 170.0, 80.0], radius: 14.0 };
        let shell = Shell { body, tail: [[110.0, 79.0], [100.0, 92.0], [90.0, 79.0]], colour: 0xffffff, line: 0xcccccc, blur: 20.0, dark: 0.2 };
        shell.draw(&mut picture);
        let pixels = picture.pixels();
        let alpha = |x: usize, y: usize| pixels[y * 200 + x] >> 24;
        assert_eq!(pixels[55 * 200 + 100], 0xffffffff);
        assert_eq!(alpha(100, 86), 255, "the tail");
        assert_eq!(alpha(0, 0), 0);
        assert!((1..120).contains(&alpha(31, 31)), "a corner is round: only shadow, {}", alpha(31, 31));
        assert!(pixels.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 0xff <= p >> 24)), "a colour above its alpha");
    }
}
