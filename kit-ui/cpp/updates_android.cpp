#include "hearth-kit-ui/updates_android.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniObject>

namespace hearth::kit {

namespace {

constexpr auto Updates = "io/github/hearth_console/kit/Updates";

} // namespace

bool mayInstall() {
  return QJniObject::callStaticMethod<jboolean>(
      Updates, "mayInstall", "(Landroid/content/Context;)Z",
      QNativeInterface::QAndroidApplication::context().object());
}

void allowInstalling() {
  QNativeInterface::QAndroidApplication::runOnAndroidMainThread([] {
    QJniObject::callStaticMethod<void>(
        Updates, "allow", "(Landroid/app/Activity;)V",
        QNativeInterface::QAndroidApplication::context().object());
  });
}

void install(rust::Str file) {
  const QJniObject path = QJniObject::fromString(
      QString::fromUtf8(file.data(), static_cast<qsizetype>(file.size())));
  QJniObject::callStaticMethod<void>(
      Updates, "install", "(Landroid/app/Activity;Ljava/lang/String;)V",
      QNativeInterface::QAndroidApplication::context().object(),
      path.object<jstring>());
}

} // namespace hearth::kit
