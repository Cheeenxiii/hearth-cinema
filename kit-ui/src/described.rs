//! Describes things to QML.

use cxx_qt_lib::{
    QList, QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant, QVariantValue,
};

/// What QML reads as an object.
pub type Described = QMap<QMapPair_QString_QVariant>;

/// How a thing is described, one after the other or all at once.
pub trait Describe: Sized {
    fn put(&mut self, name: &str, value: &impl QVariantValue);

    fn put_text(&mut self, name: &str, text: &str) {
        self.put(name, &QString::from(text));
    }

    /// Left out when there is none.
    fn put_text_if(&mut self, name: &str, text: Option<&str>) {
        if let Some(text) = text {
            self.put_text(name, text);
        }
    }

    fn with(mut self, name: &str, value: &impl QVariantValue) -> Self {
        self.put(name, value);
        self
    }

    fn text(mut self, name: &str, text: &str) -> Self {
        self.put_text(name, text);
        self
    }

    /// Left out when there is none.
    fn text_if(mut self, name: &str, text: Option<&str>) -> Self {
        self.put_text_if(name, text);
        self
    }

    fn number(self, name: &str, count: usize) -> Self {
        self.with(name, &number(count))
    }

    fn texts<'a>(self, name: &str, texts: impl IntoIterator<Item = &'a String>) -> Self {
        let mut list = QStringList::default();
        for text in texts {
            list.append(QString::from(text));
        }
        self.with(name, &list)
    }

    fn list(self, name: &str, objects: impl IntoIterator<Item = Described>) -> Self {
        let mut list = QList::<QVariant>::default();
        for object in objects {
            list.append(QVariant::from(&object));
        }
        self.with(name, &list)
    }
}

impl Describe for Described {
    fn put(&mut self, name: &str, value: &impl QVariantValue) {
        self.insert(name.into(), QVariant::from(value));
    }
}

/// A count, as QML has them.
pub fn number(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}
