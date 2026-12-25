#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>

#include <cstdint>
#include <optional>

namespace hearth::kit {

// Keeps the screen on while something plays, or is read: for the system, a
// controller is nobody at the computer.
class Awake : public QObject
{
public:
    // `application` is its name, which some desktops show.
    explicit Awake(const QString &application);

    // `title` is what plays, shown with it.
    void keep(bool playing, const QString &title);

private:
    // Asks the system for it, or lets it do as it likes again.
    void hold(const QString &title);
    void release();

    QString m_application;
    bool m_playing = false;
    // What the desktop answered with, where it does.
    std::optional<std::uint32_t> m_cookie;
};

} // namespace hearth::kit
