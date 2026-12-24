#include "hearth-cinema/window.h"

#include "hearth-cinema/factories.h"
#include "hearth-cinema/src/bridge/browser.cxxqt.h"
#include "hearth-cinema/src/bridge/linker.cxxqt.h"
#include "hearth-cinema/src/bridge/player.cxxqt.h"
#include "hearth-cinema/src/bridge/window.cxx.h"
#include "hearth-cinema/video_surface.h"

#include <QtCore/QBuffer>
#include <QtCore/QCoreApplication>
#include <QtCore/QFutureWatcher>
#include <QtCore/QLocale>
#include <QtCore/QLoggingCategory>
#include <QtCore/QTranslator>
#include <QtGui/QCursor>
#include <QtGui/QFontDatabase>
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

class PictureResponse : public QQuickImageResponse {
public:
  explicit PictureResponse(QFuture<QImage> picture) {
    connect(&m_picture, &QFutureWatcher<QImage>::finished, this,
            &QQuickImageResponse::finished);
    m_picture.setFuture(std::move(picture));
  }

  QQuickTextureFactory *textureFactory() const override {
    const QFuture<QImage> picture = m_picture.future();
    return picture.resultCount() > 0
               ? QQuickTextureFactory::textureFactoryForImage(picture.result())
               : nullptr;
  }

  QString errorString() const override {
    const QFuture<QImage> picture = m_picture.future();
    return picture.resultCount() > 0 ? QString() : QStringLiteral("no picture");
  }

  void cancel() override { m_picture.cancel(); }

private:
  QFutureWatcher<QImage> m_picture;
};

// `image://picture/<returns>/<name>`, as `BrowserRust::address` in Rust.
class PictureProvider : public QQuickAsyncImageProvider {
public:
  explicit PictureProvider(::rust::Box<Pictures> pictures)
      : m_pictures(std::move(pictures)) {}

  QQuickImageResponse *requestImageResponse(const QString &id,
                                            const QSize &size) override {
    auto reply = std::make_unique<Reply>(size);
    auto *response = new PictureResponse(reply->picture());
    m_pictures->read(id.toStdString(), std::move(reply));
    return response;
  }

private:
  ::rust::Box<Pictures> m_pictures;
};

} // namespace

Reply::Reply(const QSize &size) : m_size(size) { m_picture.start(); }

Reply::~Reply() { m_picture.finish(); }

void Reply::finish(::rust::Slice<const std::uint8_t> file,
                   std::uint32_t width) {
  QByteArray content =
      QByteArray::fromRawData(reinterpret_cast<const char *>(file.data()),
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
  if (!picture.isNull()) {
    if (m_size.isValid()) {
      picture = picture.scaled(m_size, Qt::KeepAspectRatioByExpanding,
                               Qt::SmoothTransformation);
    }
    m_picture.addResult(std::move(picture));
  }
}

Window::Window(Player &player, mpv_handle *film,
               ::rust::Box<Thumbnails> thumbnails)
    : m_player(player), m_film(film) {
  setColor(Qt::black);
  setCursor(Qt::BlankCursor);
  setResizeMode(QQuickView::SizeRootObjectToView);
  engine()->addImageProvider(QStringLiteral("thumbnail"),
                             new ThumbnailProvider(std::move(thumbnails)));
}

void Window::browse(Browser &browser, Linker &linker,
                    ::rust::Box<Pictures> pictures) {
  m_browser = &browser;
  m_linker = &linker;
  engine()->addImageProvider(QStringLiteral("picture"),
                             new PictureProvider(std::move(pictures)));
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
  if (m_browser) {
    connect(&m_player, &Player::left, m_browser, &Browser::comeBack);
    connect(m_browser, &Browser::left, qApp, &QCoreApplication::quit);
  } else {
    connect(&m_player, &Player::left, qApp, &QCoreApplication::quit);
  }
  showFullScreen();
  return true;
}

std::unique_ptr<Window> newWindow(Player &player, mpv_handle *film,
                                  ::rust::Box<Thumbnails> thumbnails) {
  return std::make_unique<Window>(player, film, std::move(thumbnails));
}

void prepareQt() {
  // libmpv draws with OpenGL, and refuses a locale whose numbers have a
  // decimal comma, which Qt takes from the environment.
  QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
  std::setlocale(LC_NUMERIC, "C");
}

::rust::Vec<::rust::String> languages() {
  ::rust::Vec<::rust::String> languages;
  for (const QString &language : QLocale::system().uiLanguages()) {
    languages.push_back(language.toStdString());
  }
  return languages;
}

void installTranslation(::rust::Slice<const std::uint8_t> translation) {
  auto *translator = new QTranslator(qApp);
  if (translator->load(translation.data(),
                       static_cast<int>(translation.size()))) {
    QCoreApplication::installTranslator(translator);
  }
}

void installTypeface(::rust::Slice<const std::uint8_t> typeface) {
  QFontDatabase::addApplicationFontFromData(QByteArray::fromRawData(
      reinterpret_cast<const char *>(typeface.data()),
      static_cast<qsizetype>(typeface.size())));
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
