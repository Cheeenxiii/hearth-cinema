#include "hearth-kit-ui/stage.h"

#include "hearth-kit-ui/src/touch.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniObject>
#include <QtGui/QWindow>

namespace hearth::kit {

namespace {

constexpr auto Stage = "io/github/hearth_console/kit/Stage";

bool isHandheld() {
  static const bool answer = QJniObject::callStaticMethod<jboolean>(
      Stage, "isHandheld", "(Landroid/content/Context;)Z",
      QNativeInterface::QAndroidApplication::context().object());
  return answer;
}

} // namespace

void takeStage(QWindow &window, Scene scene) {
  if (!isHandheld()) {
    window.showFullScreen();
    return;
  }
  if (!window.isVisible()) {
    // No button has been pressed yet.
    setTouched(true);
    // Under the bars too.
    window.setFlag(Qt::MaximizeUsingFullscreenGeometryHint);
  }
  if (scene == Scene::Pages) {
    window.showMaximized();
  } else {
    window.showFullScreen();
  }
  QNativeInterface::QAndroidApplication::runOnAndroidMainThread([scene] {
    QJniObject::callStaticMethod<void>(
        Stage, "turn", "(Landroid/app/Activity;I)V",
        QNativeInterface::QAndroidApplication::context().object(),
        static_cast<jint>(scene));
  });
}

} // namespace hearth::kit
