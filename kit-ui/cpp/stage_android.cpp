#include "hearth-kit-ui/stage.h"

#include "hearth-kit-ui/src/touch.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QJniObject>
#include <QtCore/QObject>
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

// Qt closes the window as the application ends, which frees what Android holds
// of it. The platform plugin may be telling that same object that the
// application leaves the screen, and goes on with it: `flushWindowSystemEvents`
// in `QAndroidPlatformWindow::applicationStateChanged`. It then lives as long
// as the window.
class Keeper : public QObject {
public:
  using QObject::QObject;

  bool eventFilter(QObject *, QEvent *event) override {
    return event->type() == QEvent::Close;
  }
};

} // namespace

void takeStage(QWindow &window, Scene scene) {
  const bool isFirst = !window.isVisible();
  if (isFirst) {
    window.installEventFilter(new Keeper(&window));
  }
  if (!isHandheld()) {
    window.showFullScreen();
    return;
  }
  if (isFirst) {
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
