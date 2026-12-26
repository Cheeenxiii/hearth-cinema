#pragma once

#include <QtQuick/QQuickView>

#include <memory>

#include "hearth-kit-ui/awake.h"

namespace hearth::music {

class Music;
struct MusicSetup;

// The only window, over the whole screen.
class Window : public QQuickView
{
    Q_OBJECT

public:
    // The music must outlive the window.
    explicit Window(Music &music);

    // What loads the view.
    QQmlEngine &viewEngine() { return *engine(); }
    // False when the view cannot be loaded.
    bool open();

private:
    void stayAwake();
    // Leaves the screen to what was there before.
    void makeWay();

    Music &m_music;
    kit::Awake m_awake { QStringLiteral("Hearth Music") };
};

// Gives the numbers a decimal point again: Qt takes the locale of the
// environment, and libmpv refuses a comma. Must come after the application, and
// before the player.
void writeNumbersPlainly();

std::unique_ptr<Music> newMusic(MusicSetup setup);
std::unique_ptr<Window> newWindow(Music &music);

} // namespace hearth::music
