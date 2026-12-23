//! What FFmpeg's scaler takes and its bindings leave out.

use ffmpeg_next::color::{Range, Space};
use ffmpeg_next::ffi::{
    AVColorSpace, SWS_CS_DEFAULT, sws_getCoefficients, sws_setColorspaceDetails,
};
use ffmpeg_next::frame;
use ffmpeg_next::software::scaling::Context as Scaler;

/// How many lines a picture has at most in standard definition.
const HIGHEST_STANDARD: u32 = 576;
/// The contrast and the saturation of a picture as it is.
const UNCHANGED: i32 = 1 << 16;

/// Tells the scaler how the colors of a picture are written, which it does not
/// look at. Those of high definition are not written as the others.
pub fn tell_colors(scaler: &mut Scaler, picture: &frame::Video) {
    let space = match picture.color_space() {
        Space::Unspecified if picture.height() > HIGHEST_STANDARD => Space::BT709,
        space => space,
    };
    let is_full = i32::from(picture.color_range() == Range::JPEG);
    // SAFETY: the scaler is valid, and copies the coefficients, which last as
    // long as the program.
    unsafe {
        let from = sws_getCoefficients(AVColorSpace::from(space) as i32);
        let to = sws_getCoefficients(SWS_CS_DEFAULT);
        let pointer = scaler.as_mut_ptr();
        sws_setColorspaceDetails(pointer, from, is_full, to, 1, 0, UNCHANGED, UNCHANGED);
    }
}
