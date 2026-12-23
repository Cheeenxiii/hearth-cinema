//! Brings the pictures of the films made for screens of high dynamic range to
//! the light and the colors of the others.

use ffmpeg_next::format::Pixel;
use ffmpeg_next::frame;

/// How a film writes the light of its pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// Absolute, by the curve of SMPTE ST 2084, "PQ".
    Perceptual,
    /// Relative to the screen, by the hybrid log-gamma curve, "HLG".
    HybridLog,
}

/// The light, in candelas per square metre, of a white sheet in a film of high
/// dynamic range (ITU-R BT.2408): it is the white of the other screens.
const WHITE: f32 = 203.0;
/// The screen that hybrid log-gamma is shown on by reference, in the same unit.
const REFERENCE_PEAK: f32 = 1000.0;
/// The brightest light that is still told from the white, where 1 is a white
/// sheet: few films go beyond.
const BRIGHTEST: f32 = 1000.0 / WHITE;
/// From where the light is compressed, for the brightest to still show.
const KNEE: f32 = 0.6;
/// The values of a component, in the table that gives their light.
const STEPS: u16 = 4096;

/// From a picture in [`Pixel::RGB48LE`], with the primaries of BT.2020, to one
/// in RGB on 8 bits.
pub fn to_standard(picture: &frame::Video, light: Light) -> frame::Video {
    let table: Vec<f32> = (0..STEPS)
        .map(|step| {
            let value = f32::from(step) / f32::from(STEPS - 1);
            match light {
                Light::Perceptual => perceptual(value),
                Light::HybridLog => hybrid_log(value),
            }
        })
        .collect();
    let linear = |bytes: &[u8]| {
        let value = u16::from_le_bytes([bytes[0], bytes[1]]);
        table[usize::from(value / (u16::MAX / STEPS + 1))]
    };
    let mut standard = frame::Video::new(Pixel::RGB24, picture.width(), picture.height());
    let (from, to) = (picture.stride(0), standard.stride(0));
    let width = picture.width() as usize;
    let lines = picture.data(0).chunks(from);
    for (line, shown) in lines.zip(standard.data_mut(0).chunks_mut(to)) {
        let pixels = line.chunks_exact(6).zip(shown.chunks_exact_mut(3));
        for (pixel, shown) in pixels.take(width) {
            let mut color = [
                linear(&pixel[..2]),
                linear(&pixel[2..4]),
                linear(&pixel[4..]),
            ];
            if light == Light::HybridLog {
                color = on_reference_screen(color);
            }
            shown.copy_from_slice(&shown_as(color));
        }
    }
    standard
}

/// The color on 8 bits of a light in BT.2020, where 1 is the white.
fn shown_as([red, green, blue]: [f32; 3]) -> [u8; 3] {
    // To the primaries of BT.709 (ITU-R BT.2087).
    let color = [
        1.6605 * red - 0.5876 * green - 0.0728 * blue,
        -0.1246 * red + 1.1329 * green - 0.0083 * blue,
        -0.0182 * red - 0.1006 * green + 1.1187 * blue,
    ];
    let brightest = color.into_iter().fold(0.0, f32::max);
    // All three by the same factor, which keeps the hue.
    let factor = if brightest > KNEE {
        compressed(brightest) / brightest
    } else {
        1.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    color.map(|light| ((light * factor).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8)
}

/// Bends from the knee, for the brightest light to be the white.
fn compressed(light: f32) -> f32 {
    let room = 1.0 - KNEE;
    let above = (light - KNEE) / room;
    let most = (BRIGHTEST - KNEE) / room;
    KNEE + room * above * (1.0 + above / (most * most)) / (1.0 + above)
}

/// The light of a value, by the constants of SMPTE ST 2084.
fn perceptual(value: f32) -> f32 {
    const M1: f32 = 2610.0 / 16384.0;
    const M2: f32 = 2523.0 / 32.0;
    const C1: f32 = 3424.0 / 4096.0;
    const C2: f32 = 2413.0 / 128.0;
    const C3: f32 = 2392.0 / 128.0;
    const PEAK: f32 = 10_000.0;
    let root = value.powf(1.0 / M2);
    let light = ((root - C1).max(0.0) / (C2 - C3 * root)).powf(1.0 / M1);
    light * PEAK / WHITE
}

/// The light of the scene, from 0 to 1, by the constants of ARIB STD-B67.
fn hybrid_log(value: f32) -> f32 {
    const A: f32 = 0.178_832_77;
    const B: f32 = 0.284_668_92;
    const C: f32 = 0.559_910_7;
    if value <= 0.5 {
        value * value / 3.0
    } else {
        (((value - C) / A).exp() + B) / 12.0
    }
}

/// From the light of the scene to that of the reference screen.
fn on_reference_screen(color: [f32; 3]) -> [f32; 3] {
    let [red, green, blue] = color;
    let whole = 0.2627 * red + 0.6780 * green + 0.0593 * blue;
    let factor = whole.powf(0.2) * REFERENCE_PEAK / WHITE;
    color.map(|light| light * factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_white_sheet_has_the_same_light_in_both() {
        // The values that BT.2408 gives it.
        assert!((perceptual(0.58) - 1.0).abs() < 0.02);
        let shown = on_reference_screen([hybrid_log(0.75); 3]);
        assert!((shown[0] - 1.0).abs() < 0.02, "{shown:?}");
    }

    #[test]
    fn the_brightest_still_differ() {
        let shown = [0.0, 0.5, 1.0, 2.0, 3.0, 4.0, BRIGHTEST].map(|light| shown_as([light; 3])[0]);
        assert_eq!(shown[0], 0);
        assert!(shown.is_sorted_by(|one, next| one < next), "{shown:?}");
        assert!(shown[2] > 225, "{shown:?}");
        assert_eq!(shown[6], 255);
    }

    #[test]
    fn a_color_stays_the_same() {
        // Those of BT.709, in BT.2020 (ITU-R BT.2087).
        for (light, expected) in [
            ([0.6274, 0.0691, 0.0164], [255, 0, 0]),
            ([0.3293, 0.9195, 0.0880], [0, 255, 0]),
            ([0.0433, 0.0114, 0.8956], [0, 0, 255]),
        ] {
            let shown = shown_as(light.map(|light| light * BRIGHTEST));
            let is_near = |(shown, expected): (u8, u8)| shown.abs_diff(expected) < 12;
            assert!(shown.into_iter().zip(expected).all(is_near), "{shown:?}");
        }
    }
}
