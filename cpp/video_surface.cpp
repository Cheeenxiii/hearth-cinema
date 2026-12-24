#include "hearth-cinema/video_surface.h"

#include "hearth-cinema/redraw.h"

#include <QtCore/QLoggingCategory>
#include <QtGui/QGuiApplication>
#include <QtGui/QOpenGLContext>
#include <QtOpenGL/QOpenGLFramebufferObject>
#include <QtQuick/QQuickOpenGLUtils>

#include <mpv/client.h>
#include <mpv/render_gl.h>

namespace hearth::cinema {

namespace {

Q_LOGGING_CATEGORY(lcVideo, "hearth.cinema.video")

void *openGlFunction(void *, const char *name)
{
    return reinterpret_cast<void *>(QOpenGLContext::currentContext()->getProcAddress(name));
}

// Lives on the render thread.
class VideoRenderer : public QQuickFramebufferObject::Renderer
{
public:
    ~VideoRenderer() override
    {
        if (m_context) {
            mpv_render_context_free(m_context);
        }
    }

protected:
    void synchronize(QQuickFramebufferObject *item) override
    {
        if (m_context || m_failed) {
            return;
        }
        auto *surface = static_cast<VideoSurface *>(item);
        m_failed = !createContext(surface->film());
        if (m_failed) {
            QMetaObject::invokeMethod(surface, &VideoSurface::failed, Qt::QueuedConnection);
            return;
        }
        QObject::connect(&m_redraw, &Redraw::due, surface, &QQuickItem::update,
                         Qt::QueuedConnection);
        mpv_render_context_set_update_callback(
            m_context, [](void *redraw) { Q_EMIT static_cast<Redraw *>(redraw)->due(); },
            &m_redraw);
        QMetaObject::invokeMethod(surface, &VideoSurface::ready, Qt::QueuedConnection);
    }

    void render() override
    {
        if (!m_context) {
            return;
        }
        // libmpv and the scene each expect OpenGL's default state.
        QQuickOpenGLUtils::resetOpenGLState();
        QOpenGLFramebufferObject *target = framebufferObject();
        mpv_opengl_fbo picture {
            .fbo = static_cast<int>(target->handle()),
            .w = target->width(),
            .h = target->height(),
            .internal_format = 0,
        };
        // The scene has its own pace, set by the display.
        int wait = 0;
        mpv_render_param params[] = {
            { MPV_RENDER_PARAM_OPENGL_FBO, &picture },
            { MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, &wait },
            { MPV_RENDER_PARAM_INVALID, nullptr },
        };
        mpv_render_context_render(m_context, params);
        QQuickOpenGLUtils::resetOpenGLState();
    }

private:
    bool createContext(mpv_handle *film)
    {
        mpv_opengl_init_params openGl { .get_proc_address = openGlFunction,
                                        .get_proc_address_ctx = nullptr };
        // Decoding on the GPU needs the display.
        mpv_render_param display { MPV_RENDER_PARAM_INVALID, nullptr };
#if QT_CONFIG(wayland)
        if (auto *wayland = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>()) {
            display = { MPV_RENDER_PARAM_WL_DISPLAY, wayland->display() };
        }
#endif
        mpv_render_param params[] = {
            { MPV_RENDER_PARAM_API_TYPE, const_cast<char *>(MPV_RENDER_API_TYPE_OPENGL) },
            { MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, &openGl },
            display,
            { MPV_RENDER_PARAM_INVALID, nullptr },
        };
        const int status = mpv_render_context_create(&m_context, film, params);
        if (status < 0) {
            qCCritical(lcVideo) << "libmpv cannot draw:" << mpv_error_string(status);
        }
        return status >= 0;
    }

    Redraw m_redraw;
    mpv_render_context *m_context = nullptr;
    bool m_failed = false;
};

} // namespace

QQuickFramebufferObject::Renderer *VideoSurface::createRenderer() const
{
    return new VideoRenderer;
}

} // namespace hearth::cinema
