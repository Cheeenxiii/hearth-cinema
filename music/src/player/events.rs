//! The events of libmpv that tell which song they are about: `libmpv2` leaves
//! that out.

#![allow(unsafe_code)]

use libmpv2::{Format, Mpv};
use libmpv2_sys as sys;

/// What libmpv calls each song that it was given.
pub type Entry = i64;

#[derive(Debug)]
pub enum Event {
    Started(Entry),
    Failed(Entry, libmpv2::Error),
    /// There is no more of it to play.
    Finished(Entry),
    /// Where the song is, in seconds.
    Reached(f64),
    /// How long it is, in seconds.
    Measured(f64),
    /// There is nothing left to play.
    Idle,
    Closed,
    Other,
}

const POSITION: u64 = 1;
const LENGTH: u64 = 2;

/// Asks libmpv to tell what [`next`] gives.
///
/// The event for the end of the music is deprecated in favour of the property
/// `idle-active`. But libmpv only tells the last value of a property: a song that
/// fails as soon as it opens would leave no trace of the end.
pub fn observe(mpv: &Mpv) -> Result<(), libmpv2::Error> {
    // SAFETY: the client is valid.
    let asked =
        unsafe { sys::mpv_request_event(mpv.ctx.as_ptr(), sys::mpv_event_id_MPV_EVENT_IDLE, 1) };
    if asked < 0 {
        return Err(libmpv2::Error::Raw(asked));
    }
    mpv.observe_property("duration", Format::Double, LENGTH)?;
    mpv.observe_property("time-pos", Format::Double, POSITION)
}

/// Waits for the next event. Only one thread may call it.
pub fn next(mpv: &Mpv) -> Event {
    // SAFETY: the client is valid, and its event is only read before the next
    // call.
    let event = unsafe { *sys::mpv_wait_event(mpv.ctx.as_ptr(), -1.0) };
    match event.event_id {
        sys::mpv_event_id_MPV_EVENT_SHUTDOWN => Event::Closed,
        sys::mpv_event_id_MPV_EVENT_START_FILE => {
            // SAFETY: the data of this event is of this type.
            let start = unsafe { *event.data.cast::<sys::mpv_event_start_file>() };
            Event::Started(start.playlist_entry_id)
        }
        sys::mpv_event_id_MPV_EVENT_END_FILE => {
            // SAFETY: the data of this event is of this type.
            let end = unsafe { *event.data.cast::<sys::mpv_event_end_file>() };
            match end.reason {
                sys::mpv_end_file_reason_MPV_END_FILE_REASON_ERROR => {
                    Event::Failed(end.playlist_entry_id, libmpv2::Error::Raw(end.error))
                }
                sys::mpv_end_file_reason_MPV_END_FILE_REASON_EOF => {
                    Event::Finished(end.playlist_entry_id)
                }
                _ => Event::Other,
            }
        }
        sys::mpv_event_id_MPV_EVENT_IDLE => Event::Idle,
        sys::mpv_event_id_MPV_EVENT_PROPERTY_CHANGE => {
            // SAFETY: the data of this event is of this type.
            let property = unsafe { *event.data.cast::<sys::mpv_event_property>() };
            if property.format != sys::mpv_format_MPV_FORMAT_DOUBLE {
                return Event::Other;
            }
            // SAFETY: the format tells the type of the value.
            let seconds = unsafe { *property.data.cast::<f64>() };
            match event.reply_userdata {
                POSITION => Event::Reached(seconds),
                LENGTH => Event::Measured(seconds),
                _ => Event::Other,
            }
        }
        _ => Event::Other,
    }
}
