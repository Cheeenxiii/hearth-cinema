#include "hearth-music/window.h"

#include "hearth-kit-ui/memory.h"
#include "hearth-kit-ui/stage.h"
#include "hearth-kit-ui/touch.h"
#include "hearth-music/src/bridge/music.cxxqt.h"
#include "hearth-music/src/bridge/window.cxx.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QLoggingCategory>
#include <QtGui/QCursor>
#include <QtGui/QScreen>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlError>
#include <QtQuick/QQuickItem>

#ifdef Q_OS_ANDROID
#include <QtCore/QJniObject>
#endif

#include <clocale>
#include <utility>

namespace hearth::music {

namespace {

Q_LOGGING_CATEGORY(lcWindow, "hearth.music.window")

} // namespace

Window::Window(Music &music)
    : m_music(music)
{
    setColor(Qt::black);
    setCursor(Qt::BlankCursor);
    setResizeMode(QQuickView::SizeRootObjectToView);
    kit::watchTouch(*this);
}

bool Window::open()
{
    setInitialProperties({ { QStringLiteral("music"), QVariant::fromValue(&m_music) } });
    setGeometry(screen()->geometry());
    loadFromModule("Hearth.Music", "Main");
    if (!rootObject()) {
        for (const QQmlError &error : errors()) {
            qCCritical(lcWindow) << error;
        }
        return false;
    }
    connect(&m_music, &Music::changed, this, &Window::stayAwake);
    connect(&m_music, &Music::left, qApp, &QCoreApplication::quit);
    connect(&m_music, &Music::hidden, this, &Window::makeWay);
    kit::takeStage(*this, kit::Scene::Pages);
    return true;
}

void Window::stayAwake()
{
#ifdef Q_OS_ANDROID
    // The music goes on without the screen, which only stays on for the words.
    const bool isUseful = m_music.playing() && m_music.onPlayer() && m_music.face() == Playing::Face::Words;
#else
    const bool isUseful = m_music.playing();
#endif
    m_awake.keep(isUseful, QStringLiteral("Music"));
}

void Window::makeWay()
{
#ifdef Q_OS_ANDROID
    QNativeInterface::QAndroidApplication::runOnAndroidMainThread([] {
        const QJniObject activity = QNativeInterface::QAndroidApplication::context();
        activity.callMethod<jboolean>("moveTaskToBack", true);
    });
#endif
}

void writeNumbersPlainly()
{
    std::setlocale(LC_NUMERIC, "C");
}

std::unique_ptr<Music> newMusic(MusicSetup setup)
{
    return std::make_unique<Music>(std::move(setup));
}

std::unique_ptr<Window> newWindow(Music &music)
{
    kit::freeMemoryAtOnce();
    return std::make_unique<Window>(music);
}

} // namespace hearth::music
