#include "hearth-kit-ui/touch.h"

#include "hearth-kit-ui/src/touch.cxxqt.h"

#include <QtCore/QEvent>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtGui/QEventPoint>
#include <QtGui/QGuiApplication>
#include <QtGui/QPointerEvent>
#include <QtGui/QStyleHints>

namespace hearth::kit {

namespace {

// The singleton of the view, once it has asked for it.
QPointer<Touch> view;

#ifndef Q_OS_ANDROID
// There, `HearthActivity` tells it, with the right times.
void trace(const QPointerEvent &event, Step step)
{
    if (event.pointCount() > 1)
        step = Step::Lose;
    const QPointF place = event.points().constFirst().scenePosition();
    traceFinger(step, static_cast<double>(event.timestamp()), place.x(), place.y());
}
#endif

void press(const QPointerEvent &event, bool isFinger)
{
    tellPress(isFinger);
    if (view != nullptr) {
        const QPointF place = event.points().constFirst().scenePosition();
        Q_EMIT view->pressed(place.x(), place.y());
    }
}

class Watcher : public QObject
{
public:
    using QObject::QObject;

    bool eventFilter(QObject *watched, QEvent *event) override
    {
        switch (event->type()) {
        case QEvent::TouchBegin:
        case QEvent::TabletPress: {
            const auto &finger = static_cast<QPointerEvent &>(*event);
#ifndef Q_OS_ANDROID
            trace(finger, Step::Press);
#endif
            setTouched(true);
            press(finger, true);
            break;
        }
        case QEvent::TouchUpdate:
        case QEvent::TabletMove: {
            const auto &finger = static_cast<QPointerEvent &>(*event);
#ifndef Q_OS_ANDROID
            trace(finger, Step::Go);
#endif
            const QEventPoint &point = finger.points().constFirst();
            const QPointF travel = point.globalPosition() - point.globalPressPosition();
            tellTravel(travel.x(), travel.y());
            break;
        }
        case QEvent::TouchEnd:
        case QEvent::TabletRelease:
#ifndef Q_OS_ANDROID
            trace(static_cast<QPointerEvent &>(*event), Step::Release);
#endif
            tellRelease(false);
            break;
        case QEvent::TouchCancel:
            tellRelease(true);
            break;
        case QEvent::MouseButtonPress:
        case QEvent::Wheel:
            press(static_cast<QPointerEvent &>(*event), false);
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
    // That of Android, a little less than that of Qt.
    constexpr int leastDrag = 8;
    QGuiApplication::styleHints()->setStartDragDistance(leastDrag);
    window.installEventFilter(new Watcher(&window));
}

void tellPresses(Touch &touch)
{
    view = &touch;
}

} // namespace hearth::kit
