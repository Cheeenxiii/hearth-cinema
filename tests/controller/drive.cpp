// Preloaded in an application of Qt Quick: presses the keys that stand for the
// buttons of a controller, and reads what is written on the screen, as the walk
// that DRIVE names says.
#include <QtCore/QtCore>
#include <QtGui/QtGui>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

#include <chrono>
#include <cstdio>
#include <thread>

namespace {

QQuickWindow *window()
{
    return qobject_cast<QQuickWindow *>(QGuiApplication::allWindows().value(0));
}

// Runs on the thread of the interface, and waits for it.
template<class F>
void there(F f)
{
    QMetaObject::invokeMethod(qApp, f, Qt::BlockingQueuedConnection);
}

void nap(int ms)
{
    std::this_thread::sleep_for(std::chrono::milliseconds(ms));
}

void read(const QQuickItem *item, qreal opacity, QStringList &into)
{
    opacity *= item->opacity();
    if (!item->isVisible() || opacity < 0.05)
        return;
    if (item->inherits("QQuickText")) {
        const QString text = item->property("text").toString();
        const QRectF at = item->mapRectToScene(item->boundingRect());
        if (!text.isEmpty() && QRectF({}, item->window()->size()).intersects(at))
            into << text;
    }
    for (const QQuickItem *child : item->childItems())
        read(child, opacity, into);
}

QStringList texts()
{
    QStringList found;
    there([&] { read(window()->contentItem(), 1, found); });
    return found;
}

void press(int key)
{
    for (const auto type : { QEvent::KeyPress, QEvent::KeyRelease }) {
        there([&] { QCoreApplication::postEvent(window(), new QKeyEvent(type, key, Qt::NoModifier)); });
        nap(40);
    }
    // What the key opens comes in its place.
    nap(500);
}

void walk()
{
    while (!QCoreApplication::instance())
        nap(50);
    for (bool open = false; !open; nap(50))
        there([&] { open = window() != nullptr && window()->isExposed(); });
    QFile file(qEnvironmentVariable("DRIVE"));
    if (!file.open(QIODevice::ReadOnly))
        return;
    const QMap<QString, int> buttons {
        { "up", Qt::Key_Up },       { "down", Qt::Key_Down },  { "left", Qt::Key_Left },
        { "right", Qt::Key_Right }, { "a", Qt::Key_Return },   { "b", Qt::Key_Escape },
        { "y", Qt::Key_Space },     { "menu", Qt::Key_Tab },
    };
    const QStringList lines = QString::fromUtf8(file.readAll()).split('\n');
    for (int number = 1; number <= lines.size(); ++number) {
        const QString line = lines[number - 1].trimmed();
        if (line.isEmpty() || line.startsWith('#'))
            continue;
        std::fprintf(stderr, "walk: line %d\n", number);
        const QString verb = line.section(' ', 0, 0);
        const QString rest = line.section(' ', 1);
        if (buttons.contains(verb)) {
            for (int i = 0; i < qMax(1, rest.toInt()); ++i)
                press(buttons[verb]);
            continue;
        }
        bool found = false;
        for (int tries = 0; tries < 100 && !found; ++tries, nap(100))
            found = texts().contains(rest) == (verb == "see");
        if (!found || (verb != "see" && verb != "gone")) {
            std::fprintf(stderr, "walk: failed at \"%s\", with on the screen: %s\n", qPrintable(line),
                         qPrintable(texts().join(" | ")));
            there([] { QCoreApplication::exit(1); });
            return;
        }
    }
}

} // namespace

__attribute__((constructor)) static void start()
{
    if (qEnvironmentVariableIsSet("DRIVE"))
        std::thread(walk).detach();
}
