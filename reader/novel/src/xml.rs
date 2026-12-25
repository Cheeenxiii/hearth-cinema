//! What the files of a book have in common: XML, more or less well written.

use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

/// How many times a file can be wrong before the rest of it is left.
const MOST_ERRORS: usize = 1000;

/// What a file says, as much as can be read: an end that is missing, an ampersand
/// by itself or a tag that makes no sense does not stop a book.
pub struct Events<'a> {
    reader: Reader<&'a [u8]>,
    /// What the reader reads.
    text: &'a str,
    errors: usize,
}

fn reader(xml: &str) -> Reader<&[u8]> {
    let mut reader = Reader::from_str(xml);
    let config = reader.config_mut();
    config.check_end_names = false;
    config.allow_unmatched_ends = true;
    config.allow_dangling_amp = true;
    config.expand_empty_elements = true;
    reader
}

impl<'a> Events<'a> {
    pub fn of(text: &'a str) -> Self {
        Self {
            reader: reader(text),
            text,
            errors: 0,
        }
    }
}

impl<'a> Iterator for Events<'a> {
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Event<'a>> {
        loop {
            match self.reader.read_event() {
                Ok(Event::Eof) => return None,
                Ok(event) => return Some(event),
                Err(_) if self.errors >= MOST_ERRORS => return None,
                // It goes on from the next tag.
                Err(_) => {
                    self.errors += 1;
                    let after = usize::try_from(self.reader.error_position()).ok()? + 1;
                    let rest = self.text.as_bytes().get(after..)?;
                    let next = after + rest.iter().position(|it| *it == b'<')?;
                    self.text = self.text.get(next..)?;
                    self.reader = reader(self.text);
                }
            }
        }
    }
}

/// The value of an attribute, whatever its prefix.
pub fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    let mut all = tag.attributes();
    let mut all = all.with_checks(false).flatten();
    let found = all.find(|it| it.key.local_name().as_ref() == name)?;
    let value = found.normalized_value(XmlVersion::Implicit1_0).ok()?;
    Some(value.into_owned())
}

/// What stands for a character, such as `&eacute;`.
pub fn character(entity: &BytesRef<'_>) -> Option<String> {
    let written = format!("&{};", &**entity);
    let text = quick_xml::escape::unescape(&written).ok()?;
    Some(text.into_owned())
}

/// What a piece of text says.
pub fn said(event: &Event<'_>) -> Option<String> {
    match event {
        Event::Text(text) => Some(text.xml10_content().into_owned()),
        Event::CData(text) => Some(text.xml10_content().into_owned()),
        Event::GeneralRef(entity) => character(entity),
        _ => None,
    }
}
