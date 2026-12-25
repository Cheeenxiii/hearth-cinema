#include "hearth-reader/window.h"

#include "hearth-kit-ui/memory.h"
#include "hearth-reader/src/bridge/reader.cxxqt.h"
#include "hearth-reader/src/bridge/window.cxx.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QLoggingCategory>
#include <QtGui/QCursor>
#include <QtGui/QScreen>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlError>
#include <QtQuick/QQuickItem>

#include <malloc.h>

#include <chrono>
#include <utility>

namespace hearth::reader {

namespace {

Q_LOGGING_CATEGORY(lcWindow, "hearth.reader.window")

// Whoever did not touch anything for this long does not read any more.
constexpr std::chrono::minutes LONGEST_PAGE { 10 };

// In bytes: less than a page takes, and more than all the rest.
constexpr int LARGE = 1 << 20;

} // namespace

Window::Window(Reader &reader)
    : m_reader(reader)
{
    setColor(Qt::black);
    setCursor(Qt::BlankCursor);
    setResizeMode(QQuickView::SizeRootObjectToView);
    m_attention.setSingleShot(true);
    m_attention.setInterval(LONGEST_PAGE);
}

bool Window::open()
{
    setInitialProperties({ { QStringLiteral("reader"), QVariant::fromValue(&m_reader) } });
    setGeometry(screen()->geometry());
    loadFromModule("Hearth.Reader", "Main");
    if (!rootObject()) {
        for (const QQmlError &error : errors()) {
            qCCritical(lcWindow) << error;
        }
        return false;
    }
    connect(&m_reader, &Reader::changed, this, [this] {
        m_attention.start();
        stayAwake();
    });
    connect(&m_attention, &QTimer::timeout, this, &Window::stayAwake);
    connect(&m_reader, &Reader::left, qApp, &QCoreApplication::quit);
    showFullScreen();
    return true;
}

bool Window::event(QEvent *event)
{
    if (event->type() == QEvent::TouchBegin || event->type() == QEvent::TabletPress) {
        m_reader.touched();
    }
    return QQuickView::event(event);
}

void Window::stayAwake()
{
    m_awake.keep(m_attention.isActive() && m_reader.page() == Reading::Page::Pages,
                 QStringLiteral("Reading"));
}

std::unique_ptr<Reader> newReader(ReaderSetup setup)
{
    return std::make_unique<Reader>(std::move(setup));
}

std::unique_ptr<Window> newWindow(Reader &reader)
{
    kit::freeMemoryAtOnce();
    return std::make_unique<Window>(reader);
}

void giveMemoryBack()
{
    if (mallopt(M_MMAP_THRESHOLD, LARGE) == 0) {
        qCWarning(lcWindow) << "the memory of the pages will not be given back at once";
    }
}

} // namespace hearth::reader
