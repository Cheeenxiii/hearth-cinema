#include "hearth-kit-ui/language.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QLocale>
#include <QtCore/QTranslator>
#include <QtGui/QFontDatabase>

namespace hearth::kit {

::rust::Vec<::rust::String> languages() {
  ::rust::Vec<::rust::String> languages;
  for (const QString &language : QLocale::system().uiLanguages()) {
    languages.push_back(language.toStdString());
  }
  return languages;
}

void installTranslation(::rust::Slice<const std::uint8_t> translation) {
  auto *translator = new QTranslator(qApp);
  if (translator->load(translation.data(),
                       static_cast<int>(translation.size()))) {
    QCoreApplication::installTranslator(translator);
  }
}

void installTypeface(::rust::Slice<const std::uint8_t> typeface) {
  QFontDatabase::addApplicationFontFromData(QByteArray::fromRawData(
      reinterpret_cast<const char *>(typeface.data()),
      static_cast<qsizetype>(typeface.size())));
}

} // namespace hearth::kit
