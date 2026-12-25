//! Describes things to QML.

use cxx_qt_lib::{QMap, QMapPair_QString_QVariant, QString, QVariant, QVariantValue};

/// What QML reads as an object.
pub type Described = QMap<QMapPair_QString_QVariant>;

pub fn put(described: &mut Described, name: &str, value: &impl QVariantValue) {
    described.insert(name.into(), QVariant::from(value));
}

pub fn put_text(described: &mut Described, name: &str, text: Option<&String>) {
    if let Some(text) = text {
        put(described, name, &QString::from(text));
    }
}

pub fn number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
