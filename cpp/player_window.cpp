#include "hearth-cinema/player_window.h"

#include "hearth-cinema/player_factory.h"
#include "hearth-cinema/src/bridge/player.cxxqt.h"
#include "hearth-cinema/src/bridge/window.cxx.h"
#include "hearth-cinema/video_surface.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QLocale>
#include <QtCore/QLoggingCategory>
#include <QtCore/QTranslator>
#include <QtGui/QCursor>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlError>
#include <QtQuick/QQuickImageProvider>
#include <QtQuick/QQuickItem>

#include <clocale>
#include <utility>

namespace hearth::cinema {

namespace {

Q_LOGGING_CATEGORY(lcWindow, "hearth.cinema.window")

// `image://thumbnail/<index>`
class ThumbnailProvider : public QQuickImageProvider
{
public:
    explicit ThumbnailProvider(::rust::Box<Thumbnails> thumbnails)
        : QQuickImageProvider(QQuickImageProvider::Image)
        , m_thumbnails(std::move(thumbnails))
    {
    }

    QImage requestImage(const QString &id, QSize *size, const QSize &) override
    {
        const ::rust::Vec<std::uint8_t> file = m_thumbnails->jpeg(id.toUInt());
        const QImage image =
            QImage::fromData(QByteArrayView(file.data(), static_cast<qsizetype>(file.size())),
                             "JPEG");
        if (size) {
            *size = image.size();
        }
        return image;
    }

private:
    ::rust::Box<Thumbnails> m_thumbnails;
};

} // namespace

PlayerWindow::PlayerWindow(Player &player, mpv_handle *film, ::rust::Box<Thumbnails> thumbnails)
    : m_player(player)
    , m_film(film)
{
    setColor(Qt::black);
    setCursor(Qt::BlankCursor);
    setResizeMode(QQuickView::SizeRootObjectToView);
    engine()->addImageProvider(QStringLiteral("thumbnail"),
                               new ThumbnailProvider(std::move(thumbnails)));
    connect(&m_player, &Player::left, qApp, &QCoreApplication::quit);
}

bool PlayerWindow::open()
{
    setInitialProperties({ { QStringLiteral("player"), QVariant::fromValue(&m_player) } });
    loadFromModule("Hearth.Cinema", "PlayerView");
    auto *surface = rootObject() ? rootObject()->findChild<VideoSurface *>() : nullptr;
    if (!surface) {
        for (const QQmlError &error : errors()) {
            qCCritical(lcWindow) << error;
        }
        return false;
    }
    surface->setFilm(m_film);
    // Qt draws the surface anew after the loss of its graphics context, and the
    // film, already open, goes on.
    connect(surface, &VideoSurface::ready, &m_player, &Player::open, Qt::SingleShotConnection);
    connect(surface, &VideoSurface::failed, &m_player, &Player::fail);
    showFullScreen();
    return true;
}

std::unique_ptr<PlayerWindow> newPlayerWindow(Player &player, mpv_handle *film,
                                              ::rust::Box<Thumbnails> thumbnails)
{
    return std::make_unique<PlayerWindow>(player, film, std::move(thumbnails));
}

void prepareQt()
{
    // libmpv draws with OpenGL, and refuses a locale whose numbers have a
    // decimal comma, which Qt takes from the environment.
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    std::setlocale(LC_NUMERIC, "C");
}

void installTranslation()
{
    auto *translator = new QTranslator(qApp);
    // The source text needs a translation too, for its plural forms.
    const QStringList languages = QLocale::system().uiLanguages() << QStringLiteral("en");
    for (const QString &language : languages) {
        const std::string code = language.section(QLatin1Char('-'), 0, 0).toStdString();
        const ::rust::Slice<const std::uint8_t> data = translation(code);
        if (translator->load(data.data(), static_cast<int>(data.size()))) {
            QCoreApplication::installTranslator(translator);
            return;
        }
    }
}

std::unique_ptr<Player> newPlayer(PlayerSetup setup)
{
    return std::make_unique<Player>(std::move(setup));
}

} // namespace hearth::cinema
