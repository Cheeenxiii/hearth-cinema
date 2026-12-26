#include "hearth-cinema/picture_in_picture.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniObject>
#include <QtCore/QString>

namespace hearth::cinema {

void offerPictureInPicture(::rust::i32 film, bool hasPicture, double shape,
                           ::rust::Str play, ::rust::Str pause) {
  const auto words = [](::rust::Str text) {
    return QString::fromUtf8(text.data(), static_cast<qsizetype>(text.size()));
  };
  QNativeInterface::QAndroidApplication::runOnAndroidMainThread(
      [film, hasPicture, shape, play = words(play), pause = words(pause)] {
        QJniObject::callStaticMethod<void>(
            "io/github/hearth_console/hearth_cinema/PictureInPicture", "offer",
            "(Landroid/app/Activity;IZDLjava/lang/String;Ljava/lang/String;)V",
            QNativeInterface::QAndroidApplication::context().object(),
            static_cast<jint>(film), static_cast<jboolean>(hasPicture),
            static_cast<jdouble>(shape),
            QJniObject::fromString(play).object<jstring>(),
            QJniObject::fromString(pause).object<jstring>());
      });
}

void enterPictureInPicture() {
  QNativeInterface::QAndroidApplication::runOnAndroidMainThread([] {
    QJniObject::callStaticMethod<void>(
        "io/github/hearth_console/hearth_cinema/PictureInPicture", "enter",
        "(Landroid/app/Activity;)V",
        QNativeInterface::QAndroidApplication::context().object());
  });
}

} // namespace hearth::cinema
