//! The events of libmpv that tell which song they are about: `libmpv2` leaves
//! that out.

#![allow(unsafe_code)]

use std::ffi::c_int;

use libmpv2::{Format, Mpv};
use libmpv2_sys as sys;

/// What libmpv calls each song that it was given.
pub type Entry = i64;

#[derive(Debug)]
pub enum Event {
    Started(Entry),
    Failed(Entry, libmpv2::Error),
    /// In seconds.
    Reached(f64),
    /// There is nothing left to play.
    Idle,
    Closed,
    Other,
}

const POSITION: u64 = 1;
const IDLE: u64 = 2;

/// Asks libmpv to tell what [`next`] gives.
pub fn observe(mpv: &Mpv) -> Result<(), libmpv2::Error> {
    mpv.observe_property("time-pos", Format::Double, POSITION)?;
    mpv.observe_property("idle-active", Format::Flag, IDLE)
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
            if end.reason == sys::mpv_end_file_reason_MPV_END_FILE_REASON_ERROR {
                Event::Failed(end.playlist_entry_id, libmpv2::Error::Raw(end.error))
            } else {
                Event::Other
            }
        }
        sys::mpv_event_id_MPV_EVENT_PROPERTY_CHANGE => {
            // SAFETY: the data of this event is of this type.
            let property = unsafe { *event.data.cast::<sys::mpv_event_property>() };
            match (event.reply_userdata, property.format) {
                (POSITION, sys::mpv_format_MPV_FORMAT_DOUBLE) => {
                    // SAFETY: the format tells the type of the value.
                    Event::Reached(unsafe { *property.data.cast::<f64>() })
                }
                (IDLE, sys::mpv_format_MPV_FORMAT_FLAG) => {
                    // SAFETY: the format tells the type of the value.
                    let is_idle = unsafe { *property.data.cast::<c_int>() } != 0;
                    if is_idle { Event::Idle } else { Event::Other }
                }
                _ => Event::Other,
            }
        }
        _ => Event::Other,
    }
}
