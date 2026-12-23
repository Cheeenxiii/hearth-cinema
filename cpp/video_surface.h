#pragma once

#include <QtQml/qqmlregistration.h>
#include <QtQuick/QQuickFramebufferObject>

struct mpv_handle;

namespace hearth::cinema {

// The picture of the film, which libmpv draws with OpenGL.
class VideoSurface : public QQuickFramebufferObject
{
    Q_OBJECT
    QML_ELEMENT

public:
    // The libmpv client that plays the film, which must outlive the window's
    // scene. Set before the scene is first drawn.
    void setFilm(mpv_handle *film) { m_film = film; }
    mpv_handle *film() const { return m_film; }

    Renderer *createRenderer() const override;

Q_SIGNALS:
    // libmpv can draw: a film opened from now on has its picture.
    void ready();
    // It cannot, and never will.
    void failed();

private:
    mpv_handle *m_film = nullptr;
};

} // namespace hearth::cinema
