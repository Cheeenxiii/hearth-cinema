#include "hearth-kit-ui/touch.h"

#include "hearth-kit-ui/src/touch.cxxqt.h"

#include <QtCore/QEvent>
#include <QtCore/QObject>

namespace hearth::kit {

namespace {

class Watcher : public QObject
{
public:
    using QObject::QObject;

    bool eventFilter(QObject *watched, QEvent *event) override
    {
        switch (event->type()) {
        case QEvent::TouchBegin:
        case QEvent::TabletPress:
            setTouched(true);
            break;
#ifndef Q_OS_ANDROID
        // There, `HearthActivity` tells the buttons, and these are what the
        // keyboard of the system types.
        case QEvent::KeyPress:
            setTouched(false);
            break;
#endif
        default:
            break;
        }
        return QObject::eventFilter(watched, event);
    }
};

} // namespace

void watchTouch(QObject &window)
{
    window.installEventFilter(new Watcher(&window));
}

} // namespace hearth::kit
