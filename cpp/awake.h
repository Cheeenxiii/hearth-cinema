#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>

#include <cstdint>
#include <optional>

namespace hearth::cinema {

// Keeps the screen on while something plays: for the system, a controller is
// nobody at the computer.
class Awake : public QObject
{
public:
    // `title` is what plays, which some desktops show.
    void keep(bool playing, const QString &title);

private:
    // Asks the system for it, or lets it do as it likes again.
    void hold(const QString &title);
    void release();

    bool m_playing = false;
    // What the desktop answered with, where it does.
    std::optional<std::uint32_t> m_cookie;
};

} // namespace hearth::cinema
