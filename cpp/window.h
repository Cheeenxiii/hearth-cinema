#pragma once

#include <QtCore/QFuture>
#include <QtCore/QPromise>
#include <QtGui/QImage>
#include <QtQuick/QQuickView>

#include <cstdint>
#include <memory>

#include "rust/cxx.h"

struct mpv_handle;

namespace hearth::cinema {

class Browser;
class Player;
struct Pictures;
struct Thumbnails;

// A picture that the view waits for, given from another thread.
class Reply
{
public:
    Reply();
    ~Reply();

    QFuture<QImage> picture() const { return m_picture.future(); }
    bool wanted() const { return !m_picture.isCanceled(); }
    // Takes a JPEG, a PNG or a GIF file.
    void finish(::rust::Slice<const std::uint8_t> file);

private:
    QPromise<QImage> m_picture;
};

// The only window, over the whole screen.
class Window : public QQuickView
{
    Q_OBJECT

public:
    Window(Player &player, mpv_handle *film, ::rust::Box<Thumbnails> thumbnails);

    // Shows titles too; without, the application ends with the film. To call
    // before `open`.
    void browse(Browser &browser, ::rust::Box<Pictures> pictures);
    // False when the view cannot be loaded.
    bool open();

private:
    Player &m_player;
    Browser *m_browser = nullptr;
    mpv_handle *m_film;
};

std::unique_ptr<Window> newWindow(Player &player, mpv_handle *film,
                                  ::rust::Box<Thumbnails> thumbnails);

// To call once Qt has started, before the first window.
void prepareQt();

// The languages of the system, the one it prefers first.
::rust::Vec<::rust::String> languages();

// Shows the interface in this language. The data must outlive the application.
void installTranslation(::rust::Slice<const std::uint8_t> translation);

} // namespace hearth::cinema
