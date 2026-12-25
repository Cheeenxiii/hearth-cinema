//! Pictures as electronic ink shows them: in sixteen greys, on white paper.

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use hearth_ink::canvas::Shade;

/// From one grey of the screen to the next.
const STEP: i32 = 17;

/// A picture in greys, row after row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grey {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Shade>,
}

impl Grey {
    /// From pixels in red, green, blue and opacity, which the others are multiplied
    /// by.
    pub fn of(width: u32, height: u32, pixels: &[u8]) -> Self {
        let grey = |&[red, green, blue, opacity]: &[u8; 4]| {
            let [red, green, blue] = [red, green, blue].map(u32::from);
            // The weights of the eye, for 256.
            let light = (54 * red + 183 * green + 19 * blue + 128) >> 8;
            light as u8 + (u8::MAX - opacity)
        };
        Self {
            width,
            height,
            pixels: pixels.as_chunks().0.iter().map(grey).collect(),
        }
    }

    /// The same at another size, if either can be.
    pub fn resized(self, width: u32, height: u32) -> Option<Self> {
        if (self.width, self.height) == (width, height) {
            return Some(self);
        }
        let whole = ImageRef::new(self.width, self.height, &self.pixels, PixelType::U8).ok()?;
        let mut resized = Image::new(width, height, PixelType::U8);
        let filter = ResizeAlg::Convolution(FilterType::Lanczos3);
        let options = ResizeOptions::new().resize_alg(filter);
        Resizer::new().resize(&whole, &mut resized, &options).ok()?;
        Some(Self {
            width,
            height,
            pixels: resized.into_vec(),
        })
    }

    /// Gives each pixel one of the greys of the screen, so that those around it make
    /// up for the difference: a sky has no bands.
    pub fn dither(&mut self) {
        /// The order in which the pixels of a square go to the lighter grey.
        const ORDER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        let rows = self.pixels.chunks_exact_mut(self.width.max(1) as usize);
        for (row, order) in rows.zip(ORDER.iter().cycle()) {
            for (pixel, order) in row.iter_mut().zip(order.iter().cycle()) {
                let more = (order * STEP + STEP / 2) / 16;
                *pixel = ((i32::from(*pixel) + more) / STEP * STEP) as Shade;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use hearth_ink::canvas::{BLACK, WHITE};

    use super::*;

    #[test]
    fn a_grey_between_two_of_the_screen_is_made_of_both() {
        for grey in [0, 5, 60, 128, 200, 250, 255] {
            let mut picture = Grey::of(32, 32, &[grey, grey, grey, 255].repeat(1024));
            picture.dither();
            assert!(picture.pixels.iter().all(|it| i32::from(*it) % STEP == 0));
            let sum: u32 = picture.pixels.iter().map(|it| u32::from(*it)).sum();
            let mean = f64::from(sum) / 1024.0;
            assert!((mean - f64::from(grey)).abs() < 1.5, "{grey}: {mean}");
        }
    }

    #[test]
    fn what_is_clear_shows_the_paper() {
        let picture = Grey::of(2, 1, &[0, 0, 0, 0, 0, 0, 0, 255]);
        assert_eq!(picture.pixels, [WHITE, BLACK]);
    }

    #[test]
    fn a_picture_comes_to_its_size() {
        let picture = Grey::of(2, 2, &[255; 16]).resized(5, 3);
        assert_eq!(picture.map(|it| it.pixels), Some(vec![WHITE; 15]));
    }
}
