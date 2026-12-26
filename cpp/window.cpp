#include "hearth-cinema/window.h"

#include "hearth-cinema/factories.h"
#include "hearth-cinema/src/bridge/browser.cxxqt.h"
#include "hearth-cinema/src/bridge/linker.cxxqt.h"
#include "hearth-cinema/src/bridge/player.cxxqt.h"
#include "hearth-cinema/src/bridge/window.cxx.h"
#include "hearth-cinema/video_surface.h"
#include "hearth-kit-ui/memory.h"
#include "hearth-kit-ui/touch.h"

#include <QtCore/QBuffer>
#include <QtCore/QCoreApplication>
#include <QtCore/QLoggingCategory>
#include <QtGui/QCursor>
#include <QtGui/QGuiApplication>
#include <QtGui/QImageReader>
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
class ThumbnailProvider : public QQuickImageProvider {
public:
  explicit ThumbnailProvider(::rust::Box<Thumbnails> thumbnails)
      : QQuickImageProvider(QQuickImageProvider::Image),
        m_thumbnails(std::move(thumbnails)) {}

  QImage requestImage(const QString &id, QSize *size, const QSize &) override {
    const Thumbnail thumbnail = m_thumbnails->at(id.toUInt());
    QByteArray file = QByteArray::fromRawData(
        reinterpret_cast<const char *>(thumbnail.jpeg.data()),
        static_cast<qsizetype>(thumbnail.jpeg.size()));
    QBuffer buffer(&file);
    QImageReader reader(&buffer, "JPEG");
    const Area &area = thumbnail.area;
    reader.setClipRect(QRect(static_cast<int>(area.x), static_cast<int>(area.y),
                             static_cast<int>(area.width),
                             static_cast<int>(area.height)));
    const QImage image = reader.read();
    if (size) {
      *size = image.size();
    }
    return image;
  }

private:
  ::rust::Box<Thumbnails> m_thumbnails;
};

} // namespace

Window::Window(Player &player, mpv_handle *film,
               ::rust::Box<Thumbnails> thumbnails)
    : m_player(player), m_film(film) {
  setColor(Qt::black);
  setCursor(Qt::BlankCursor);
  kit::watchTouch(*this);
  setResizeMode(QQuickView::SizeRootObjectToView);
  engine()->addImageProvider(QStringLiteral("thumbnail"),
                             new ThumbnailProvider(std::move(thumbnails)));
}

void Window::browse(Browser &browser, Linker &linker) {
  m_browser = &browser;
  m_scene = kit::Scene::Pages;
  m_linker = &linker;
}

bool Window::open() {
  setInitialProperties(
      {{QStringLiteral("player"), QVariant::fromValue(&m_player)},
       {QStringLiteral("browser"), QVariant::fromValue(m_browser)},
       {QStringLiteral("linker"), QVariant::fromValue(m_linker)}});
  // The pictures are read at their size on the screen.
  setGeometry(screen()->geometry());
  loadFromModule("Hearth.Cinema", "Main");
  auto *surface =
      rootObject() ? rootObject()->findChild<VideoSurface *>() : nullptr;
  if (!surface) {
    for (const QQmlError &error : errors()) {
      qCCritical(lcWindow) << error;
    }
    return false;
  }
  surface->setFilm(m_film);
  connect(surface, &VideoSurface::failed, &m_player,
          [this] { m_player.setDrawable(false); });
  // Qt draws the surface anew after the loss of its graphics context, and the
  // film, already open, goes on.
  connect(
      surface, &VideoSurface::ready, &m_player,
      [this] { m_player.setDrawable(true); }, Qt::SingleShotConnection);
  connect(&m_player, &Player::changed, &m_awake, [this] {
    m_awake.keep(m_player.isPlaying(), m_player.title());
  });
  connect(qGuiApp, &QGuiApplication::applicationStateChanged, &m_player,
          [this](Qt::ApplicationState state) {
            if (state == Qt::ApplicationSuspended) {
              m_player.suspend();
            }
          });
  const auto offer = [this] {
    const bool isFilm = m_scene == kit::Scene::Film && !m_player.failed();
    kit::offerPictureInPicture(!isFilm           ? kit::Playback::Nothing
                               : m_player.paused() ? kit::Playback::Paused
                                                   : kit::Playback::Playing,
                               m_player.shape());
  };
  connect(&m_player, &Player::changed, this, offer);
  if (m_browser) {
    connect(&m_player, &Player::left, m_browser, &Browser::comeBack);
    connect(m_browser, &Browser::left, qApp, &QCoreApplication::quit);
    connect(m_browser, &Browser::changed, this, [this, offer] {
      const kit::Scene scene =
          m_browser->playing() ? kit::Scene::Film : kit::Scene::Pages;
      if (std::exchange(m_scene, scene) != scene) {
        kit::takeStage(*this, scene);
        offer();
      }
    });
  } else {
    connect(&m_player, &Player::left, qApp, &QCoreApplication::quit);
  }
  kit::takeStage(*this, m_scene);
  return true;
}

std::unique_ptr<Window> newWindow(Player &player, mpv_handle *film,
                                  ::rust::Box<Thumbnails> thumbnails) {
  kit::freeMemoryAtOnce();
  return std::make_unique<Window>(player, film, std::move(thumbnails));
}

void prepareQt() {
  // libmpv draws with OpenGL, and refuses a locale whose numbers have a
  // decimal comma, which Qt takes from the environment.
  QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
  std::setlocale(LC_NUMERIC, "C");
}

std::unique_ptr<Player> newPlayer(PlayerSetup setup) {
  return std::make_unique<Player>(std::move(setup));
}

std::unique_ptr<Linker> newLinker(LinkerSetup setup) {
  return std::make_unique<Linker>(std::move(setup));
}

std::unique_ptr<Browser> newBrowser(BrowserSetup setup) {
  return std::make_unique<Browser>(std::move(setup));
}

} // namespace hearth::cinema
