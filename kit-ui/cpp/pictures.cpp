#include "hearth-kit-ui/pictures.h"

#include "hearth-kit-ui/src/pictures.cxx.h"

#include <QtCore/QBuffer>
#include <QtCore/QFutureWatcher>
#include <QtGui/QImageReader>
#include <QtQuick/QQuickAsyncImageProvider>

#include <cstddef>
#include <memory>
#include <utility>

namespace hearth::kit {

namespace {

class PictureResponse : public QQuickImageResponse
{
public:
    explicit PictureResponse(QFuture<QImage> picture)
    {
        connect(&m_picture, &QFutureWatcher<QImage>::finished, this,
                &QQuickImageResponse::finished);
        m_picture.setFuture(std::move(picture));
    }

    QQuickTextureFactory *textureFactory() const override
    {
        const QFuture<QImage> picture = m_picture.future();
        return picture.resultCount() > 0
            ? QQuickTextureFactory::textureFactoryForImage(picture.result())
            : nullptr;
    }

    QString errorString() const override
    {
        const QFuture<QImage> picture = m_picture.future();
        return picture.resultCount() > 0 ? QString() : QStringLiteral("no picture");
    }

    void cancel() override { m_picture.cancel(); }

private:
    QFutureWatcher<QImage> m_picture;
};

class PictureProvider : public QQuickAsyncImageProvider
{
public:
    PictureProvider(qsizetype memory, ::rust::Box<Pictures> pictures)
        : m_shown(std::make_shared<Shown>(memory))
        , m_pictures(std::move(pictures))
    {
    }

    QQuickImageResponse *requestImageResponse(const QString &id, const QSize &size) override
    {
        const QString address = QStringLiteral("%1 %2x%3").arg(id).arg(size.width()).arg(size.height());
        if (const QImage picture = m_shown->find(address); !picture.isNull()) {
            return new PictureResponse(QtFuture::makeReadyValueFuture(picture));
        }
        auto reply = std::make_unique<Reply>(address, size, m_shown);
        auto *response = new PictureResponse(reply->picture());
        m_pictures->read(id.toStdString(), std::move(reply));
        return response;
    }

private:
    std::shared_ptr<Shown> m_shown;
    ::rust::Box<Pictures> m_pictures;
};

} // namespace

QImage Shown::find(const QString &address)
{
    const QMutexLocker lock(&m_mutex);
    const QImage *picture = m_pictures.object(address);
    return picture == nullptr ? QImage() : *picture;
}

void Shown::keep(const QString &address, const QImage &picture)
{
    const QMutexLocker lock(&m_mutex);
    m_pictures.insert(address, new QImage(picture), picture.sizeInBytes());
}

Reply::Reply(QString address, const QSize &size, std::shared_ptr<Shown> shown)
    : m_address(std::move(address))
    , m_size(size)
    , m_shown(std::move(shown))
{
    m_picture.start();
}

Reply::~Reply()
{
    m_picture.finish();
}

void Reply::finishFile(::rust::Slice<const std::uint8_t> file, std::uint32_t width)
{
    QByteArray content = QByteArray::fromRawData(reinterpret_cast<const char *>(file.data()),
                                                 static_cast<qsizetype>(file.size()));
    QBuffer buffer(&content);
    QImageReader reader(&buffer);
    const QSize size = reader.size();
    if (width > 0 && size.width() > static_cast<int>(width)) {
        reader.setScaledSize(
            size.scaled(static_cast<int>(width), size.height(), Qt::KeepAspectRatio)
                .expandedTo(QSize(1, 1)));
    }
    QImage picture = reader.read();
    if (picture.isNull()) {
        return;
    }
    if (m_size.isValid()) {
        picture = picture.scaled(m_size, Qt::KeepAspectRatioByExpanding, Qt::SmoothTransformation);
    }
    m_shown->keep(m_address, picture);
    m_picture.addResult(std::move(picture));
}

void Reply::finishPixels(std::uint32_t width, std::uint32_t height,
                         ::rust::Slice<const std::uint8_t> pixels)
{
    if (pixels.empty() || pixels.size() != std::size_t { 4 } * width * height) {
        return;
    }
    const QImage picture(pixels.data(), static_cast<int>(width), static_cast<int>(height),
                         4 * static_cast<qsizetype>(width), QImage::Format_RGBA8888_Premultiplied);
    m_picture.addResult(picture.copy());
}

void providePictures(QQmlEngine &engine, const QString &name, std::size_t memory,
                     ::rust::Box<Pictures> pictures)
{
    engine.addImageProvider(name, new PictureProvider(static_cast<qsizetype>(memory), std::move(pictures)));
}

} // namespace hearth::kit
