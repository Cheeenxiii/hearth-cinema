//! The screen, whose pixels are in memory, and FBInk to have the ink follow them.

#![allow(unsafe_code)]

use std::ffi::c_int;
use std::{io, slice};

use hearth_ink::canvas::{Canvas, Rect, WHITE};

use crate::device::Refresh;

/// As `screen.c` has it.
#[repr(C)]
#[derive(Debug, Default)]
struct About {
    width: u32,
    height: u32,
    stride: u32,
    depth: u32,
    is_inverted: bool,
}

unsafe extern "C" {
    fn fbink_open() -> c_int;
    fn fbink_close(fd: c_int) -> c_int;
    fn fbink_get_fb_pointer(fd: c_int, size: *mut usize) -> *mut u8;
    fn hearth_screen_start(fd: c_int, about: *mut About) -> c_int;
    fn hearth_screen_refresh(
        fd: c_int,
        left: u32,
        top: u32,
        width: u32,
        height: u32,
        refresh: c_int,
    ) -> c_int;
}

/// The ink does not move for less than this, across or down.
const LEAST: i32 = 2;

/// FBInk tells what went wrong by a negative number.
fn done(result: c_int) -> io::Result<c_int> {
    if result < 0 {
        return Err(io::Error::from_raw_os_error(-result));
    }
    Ok(result)
}

pub struct Screen {
    width: u16,
    height: u16,
    stride: usize,
    is_inverted: bool,
    /// Of `open`.
    pixels: &'static mut [u8],
    open: Open,
}

impl Screen {
    pub fn open() -> io::Result<Self> {
        // SAFETY: it takes nothing. `Open` closes what it opens.
        let open = Open(done(unsafe { fbink_open() })?);
        let mut about = About::default();
        // SAFETY: the screen is open, and `about` is the structure that it fills.
        done(unsafe { hearth_screen_start(open.0, &mut about) })?;
        let unsupported = || io::Error::new(io::ErrorKind::Unsupported, format!("{about:?}"));
        let stride = about.stride as usize;
        let width = u16::try_from(about.width).map_err(|_| unsupported())?;
        let height = u16::try_from(about.height).map_err(|_| unsupported())?;
        if about.depth != 8 || stride < usize::from(width) {
            return Err(unsupported());
        }
        let mut size = 0;
        // SAFETY: the screen is open, and `size` is there to be written.
        let start = unsafe { fbink_get_fb_pointer(open.0, &mut size) };
        if start.is_null() || size < stride * usize::from(height) {
            return Err(unsupported());
        }
        // SAFETY: FBInk maps as many bytes there until `fbink_close`, which only
        // comes once both are dropped, and nothing else uses them.
        let pixels = unsafe { slice::from_raw_parts_mut(start, size) };
        Ok(Self {
            width,
            height,
            stride,
            is_inverted: about.is_inverted,
            pixels,
            open,
        })
    }

    pub const fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    /// Shows this area of a picture that is as large as the screen.
    pub fn show(&mut self, canvas: &Canvas, area: Rect, refresh: Refresh) -> io::Result<()> {
        let screen = Rect::new(0, 0, self.width.into(), self.height.into());
        let area = area.within(screen).within(canvas.bounds());
        if area.is_empty() {
            return Ok(());
        }
        let area = Rect::new(
            area.x.min(screen.width - LEAST),
            area.y.min(screen.height - LEAST),
            area.width.max(LEAST),
            area.height.max(LEAST),
        );
        for y in area.y..area.bottom() {
            let row = canvas.row(y, area.x, area.right());
            let start = y as usize * self.stride + area.x as usize;
            let shown = &mut self.pixels[start..start + row.len()];
            shown.copy_from_slice(row);
            if self.is_inverted {
                shown.iter_mut().for_each(|pixel| *pixel = WHITE - *pixel);
            }
        }
        let refresh = match refresh {
            Refresh::Part => 0,
            Refresh::Page => 1,
            Refresh::Clean => 2,
        };
        let [left, top, width, height] =
            [area.x, area.y, area.width, area.height].map(|it| it as u32);
        // SAFETY: the screen is open until this is dropped.
        done(unsafe { hearth_screen_refresh(self.open.0, left, top, width, height, refresh) })?;
        Ok(())
    }
}

/// Closed once nobody uses it.
struct Open(c_int);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: it was opened by `fbink_open`, and is closed once.
        unsafe { fbink_close(self.0) };
    }
}
