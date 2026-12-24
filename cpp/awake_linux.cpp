#include "hearth-cinema/awake.h"

#include <QtCore/QLoggingCategory>
#include <QtDBus/QDBusConnection>
#include <QtDBus/QDBusMessage>
#include <QtDBus/QDBusPendingCallWatcher>
#include <QtDBus/QDBusPendingReply>

namespace hearth::cinema {

namespace {

Q_LOGGING_CATEGORY(lcAwake, "hearth.cinema.awake")

// https://specifications.freedesktop.org/idle-inhibit-spec/latest/
QDBusMessage call(const QString &method)
{
    const QString name = QStringLiteral("org.freedesktop.ScreenSaver");
    QDBusMessage call = QDBusMessage::createMethodCall(
        name, QStringLiteral("/org/freedesktop/ScreenSaver"), name, method);
    call.setAutoStartService(false);
    return call;
}

void letGo(std::uint32_t cookie)
{
    QDBusConnection::sessionBus().send(call(QStringLiteral("UnInhibit")) << cookie);
}

} // namespace

void Awake::hold(const QString &title)
{
    const QDBusMessage inhibit = call(QStringLiteral("Inhibit")) << QStringLiteral("Hearth Cinema")
                                                                 << title;
    auto *answer =
        new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(inhibit), this);
    connect(answer, &QDBusPendingCallWatcher::finished, this, [this, answer] {
        answer->deleteLater();
        const QDBusPendingReply<std::uint32_t> cookie = *answer;
        if (cookie.isError()) {
            qCInfo(lcAwake) << "the screen may turn off:" << cookie.error().message();
            return;
        }
        // It may be paused by now, or paused and played again.
        if (m_playing && !m_cookie) {
            m_cookie = cookie.value();
        } else {
            letGo(cookie.value());
        }
    });
}

void Awake::release()
{
    if (m_cookie) {
        letGo(*m_cookie);
        m_cookie.reset();
    }
}

} // namespace hearth::cinema
