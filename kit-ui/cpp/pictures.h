#pragma once

#include <QtCore/QCache>
#include <QtCore/QFuture>
#include <QtCore/QMutex>
#include <QtCore/QPromise>
#include <QtCore/QSize>
#include <QtCore/QString>
#include <QtGui/QImage>
#include <QtQml/QQmlEngine>

#include <cstdint>
#include <memory>

#include "rust/cxx.h"

namespace hearth::kit {

struct Pictures;

// The last pictures that were read from files, so that a view that shows one again
// has it at once: Qt forgets nearly all those that are off the screen.
class Shown
{
public:
    // At most so many bytes.
    explicit Shown(qsizetype most) : m_pictures(most) {}

    QImage find(const QString &address);
    void keep(const QString &address, const QImage &picture);

private:
    QMutex m_mutex;
    QCache<QString, QImage> m_pictures;
};

// Who waits for a picture, given from another thread. Destroyed before, the picture
// is missing.
class Reply
{
public:
    // The picture of a file is given in this size, or larger to keep its
    // proportions; an invalid one stands for its own.
    Reply(QString address, const QSize &size, std::shared_ptr<Shown> shown);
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
    QString m_address;
    QSize m_size;
    std::shared_ptr<Shown> m_shown;
};

// Has the engine find in `pictures` what is at `image://<name>/`, and keep up to
// `memory` bytes of what comes from files.
void providePictures(QQmlEngine &engine, const QString &name, std::size_t memory,
                     ::rust::Box<Pictures> pictures);

} // namespace hearth::kit
