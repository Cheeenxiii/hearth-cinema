//! Reads novels and lays out their pages, for a television as for an e-reader.
//! It opens no window, asks nothing of the system and starts no thread: the
//! typefaces are given to it, and what it draws is an array of bytes.
//!
//! An [`epub::Epub`] gives its chapters as [`text::Chapter`], which
//! [`layout::lay`] cuts into pages for a sheet and for the settings of the
//! reader. [`draw::draw`] makes the picture of one. A [`place::Place`] is the
//! same on every device, whatever its pages are.

pub mod draw;
pub mod epub;
pub mod fonts;
pub mod layout;
pub mod place;
mod style;
pub mod text;
mod xml;
