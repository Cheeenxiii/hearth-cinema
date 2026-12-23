//! How FFmpeg's frames write their colors, which its bindings read as
//! enumerations: a file can hold a number that these do not have.

use std::ffi::c_int;

use ffmpeg_next::ffi::{
    AVColorRange, AVColorSpace, AVColorTransferCharacteristic, SWS_CS_DEFAULT, sws_getCoefficients,
    sws_setColorspaceDetails,
};
use ffmpeg_next::frame;
use ffmpeg_next::software::scaling::Context as Scaler;

use crate::tone::Light;

/// How many lines a picture has at most in standard definition.
const HIGHEST_STANDARD: u32 = 576;
/// The contrast and the saturation of a picture as it is.
const UNCHANGED: i32 = 1 << 16;

/// The light of a picture of high dynamic range; `None` for the others.
pub fn light(picture: &frame::Video) -> Option<Light> {
    // SAFETY: the frame is valid, and this is a number in C.
    let transfer = unsafe {
        let frame = picture.as_ptr();
        (&raw const (*frame).color_trc).cast::<c_int>().read()
    };
    if transfer == AVColorTransferCharacteristic::AVCOL_TRC_SMPTE2084 as c_int {
        Some(Light::Perceptual)
    } else if transfer == AVColorTransferCharacteristic::AVCOL_TRC_ARIB_STD_B67 as c_int {
        Some(Light::HybridLog)
    } else {
        None
    }
}

/// Tells the scaler how the colors of a picture are written, which it does not
/// look at. Those of high
/// definition, and of high dynamic range, are not written as the others.
pub fn tell_colors(scaler: &mut Scaler, picture: &frame::Video) {
    // SAFETY: the frame is valid, and both are numbers in C.
    let (space, range) = unsafe {
        let frame = picture.as_ptr();
        (
            (&raw const (*frame).colorspace).cast::<c_int>().read(),
            (&raw const (*frame).color_range).cast::<c_int>().read(),
        )
    };
    let is_unknown = space == AVColorSpace::AVCOL_SPC_UNSPECIFIED as c_int;
    let space = if is_unknown && light(picture).is_some() {
        AVColorSpace::AVCOL_SPC_BT2020_NCL as c_int
    } else if is_unknown && picture.height() > HIGHEST_STANDARD {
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
