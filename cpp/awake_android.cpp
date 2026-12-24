#include "hearth-cinema/awake.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniObject>

namespace hearth::cinema {

namespace {

// `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON`
constexpr jint KeepScreenOn = 0x80;

// Android only takes it from the thread of its own interface.
void tellWindow(bool on) {
  QNativeInterface::QAndroidApplication::runOnAndroidMainThread([on] {
    const QJniObject activity = QNativeInterface::QAndroidApplication::context();
    const QJniObject window =
        activity.callObjectMethod("getWindow", "()Landroid/view/Window;");
    if (window.isValid()) {
      window.callMethod<void>(on ? "addFlags" : "clearFlags", "(I)V",
                              KeepScreenOn);
    }
  });
}

} // namespace

void Awake::hold(const QString &) { tellWindow(true); }

void Awake::release() { tellWindow(false); }

} // namespace hearth::cinema
