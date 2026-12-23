//! What FFmpeg's scaler takes and its bindings leave out.

use std::ffi::c_int;

use ffmpeg_next::ffi::{
    AVColorRange, AVColorSpace, SWS_CS_DEFAULT, sws_getCoefficients, sws_setColorspaceDetails,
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
    // SAFETY: the frame is valid. Both are read as the numbers that they are in
    // C: a file can hold one that the enumeration does not have.
    let (space, range) = unsafe {
        let frame = picture.as_ptr();
        (
            (&raw const (*frame).colorspace).cast::<c_int>().read(),
            (&raw const (*frame).color_range).cast::<c_int>().read(),
        )
    };
    let is_unknown = space == AVColorSpace::AVCOL_SPC_UNSPECIFIED as c_int;
    let space = if is_unknown && picture.height() > HIGHEST_STANDARD {
        AVColorSpace::AVCOL_SPC_BT709 as c_int
    } else {
        space
    };
    let is_full = c_int::from(range == AVColorRange::AVCOL_RANGE_JPEG as c_int);
    // SAFETY: the scaler is valid, and copies the coefficients, which last as
    // long as the program, and which are the usual ones for a space that it
    // does not know.
    unsafe {
        let from = sws_getCoefficients(space);
        let to = sws_getCoefficients(SWS_CS_DEFAULT);
        let pointer = scaler.as_mut_ptr();
        sws_setColorspaceDetails(pointer, from, is_full, to, 1, 0, UNCHANGED, UNCHANGED);
    }
}
