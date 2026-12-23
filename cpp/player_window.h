#pragma once

#include <QtQuick/QQuickView>

#include <memory>

#include "rust/cxx.h"

struct mpv_handle;

namespace hearth::cinema {

class Player;
struct Thumbnails;

// The window that shows a film, over the whole screen.
class PlayerWindow : public QQuickView
{
    Q_OBJECT

public:
    PlayerWindow(Player &player, mpv_handle *film, ::rust::Box<Thumbnails> thumbnails);

    // False when the view cannot be loaded.
    bool open();

private:
    Player &m_player;
    mpv_handle *m_film;
};

// The caller keeps the player and the film for as long as the window.
std::unique_ptr<PlayerWindow> newPlayerWindow(Player &player, mpv_handle *film,
                                              ::rust::Box<Thumbnails> thumbnails);

// To call once Qt has started, before the first window.
void prepareQt();

// Shows the interface in the language of the system.
void installTranslation();

} // namespace hearth::cinema
