#pragma once

#include <QtCore/QFuture>
#include <QtCore/QPromise>
#include <QtCore/QSize>
#include <QtCore/QString>
#include <QtGui/QImage>
#include <QtQml/QQmlEngine>

#include <cstdint>

#include "rust/cxx.h"

namespace hearth::kit {

struct Pictures;

// Who waits for a picture, given from another thread. Destroyed before, the picture
// is missing.
class Reply
{
public:
    // The picture of a file is given in this size, or larger to keep its
    // proportions; an invalid one stands for its own.
    explicit Reply(const QSize &size);
    ~Reply();

    QFuture<QImage> picture() const { return m_picture.future(); }
    bool wanted() const { return !m_picture.isCanceled(); }
    // Takes a JPEG, a PNG or a GIF file, to show at most `width` wide.
    void finishFile(::rust::Slice<const std::uint8_t> file, std::uint32_t width);
    // Copies the pixels: red, green, blue and opacity. In another number than the
    // size asks for, the picture is missing.
    void finishPixels(std::uint32_t width, std::uint32_t height,
                      ::rust::Slice<const std::uint8_t> pixels);

private:
    QPromise<QImage> m_picture;
    QSize m_size;
};

// Has the engine find in `pictures` what is at `image://<name>/`.
void providePictures(QQmlEngine &engine, const QString &name, ::rust::Box<Pictures> pictures);

} // namespace hearth::kit
