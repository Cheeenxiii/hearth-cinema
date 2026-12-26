#include "hearth-music/device_android.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniArray>
#include <QtCore/QJniObject>

namespace hearth::music {

namespace {

QJniObject deviceSongs()
{
    const QJniObject activity = QNativeInterface::QAndroidApplication::context();
    return QJniObject::callStaticObjectMethod(
        "io/github/hearth_console/hearth_music/DeviceSongs", "of",
        "(Lio/github/hearth_console/kit/HearthActivity;)Lio/github/hearth_console/hearth_music/DeviceSongs;",
        activity.object());
}

} // namespace

rust::String readDeviceSongs()
{
    return deviceSongs().callObjectMethod("read", "()Ljava/lang/String;").toString().toStdString();
}

rust::Vec<std::uint8_t> deviceCover(rust::Str path, std::uint32_t width)
{
    const QJniObject file = QJniObject::fromString(QString::fromUtf8(path.data(), static_cast<qsizetype>(path.size())));
    const QJniObject bytes = deviceSongs().callObjectMethod("cover", "(Ljava/lang/String;I)[B", file.object<jstring>(),
                                                            static_cast<jint>(width));
    rust::Vec<std::uint8_t> cover;
    if (bytes.isValid()) {
        for (const jbyte byte : QJniArray<jbyte>(bytes).toContainer()) {
            cover.push_back(static_cast<std::uint8_t>(byte));
        }
    }
    return cover;
}

void askForDeviceSongs()
{
    QNativeInterface::QAndroidApplication::runOnAndroidMainThread([] { deviceSongs().callMethod<void>("ask"); });
}

} // namespace hearth::music
