#include "hearth-music/session_android.h"

#include <QtCore/QByteArray>
#include <QtCore/QCoreApplication>
#include <QtCore/QJniArray>
#include <QtCore/QJniObject>

namespace hearth::music {

namespace {

constexpr auto SERVICE = "io/github/hearth_console/hearth_music/MusicService";

jstring text(const QJniObject &string)
{
    return string.object<jstring>();
}

QJniObject javaString(rust::Str string)
{
    return QJniObject::fromString(QString::fromUtf8(string.data(), static_cast<qsizetype>(string.size())));
}

} // namespace

void showSong(std::uint64_t number, rust::Str title, rust::Str artist, rust::Str album, double length, double position,
              bool isPlaying, bool canSkip)
{
    QJniObject::callStaticMethod<void>(
        SERVICE, "show",
        "(Landroid/content/Context;JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;DDZZ)V",
        QNativeInterface::QAndroidApplication::context().object(), static_cast<jlong>(number),
        text(javaString(title)), text(javaString(artist)), text(javaString(album)), length, position, isPlaying,
        canSkip);
}

void showCover(std::uint64_t number, rust::Slice<const std::uint8_t> file)
{
    const char *bytes = reinterpret_cast<const char *>(file.data());
    const QJniArray<jbyte> array(QByteArray::fromRawData(bytes, static_cast<qsizetype>(file.size())));
    QJniObject::callStaticMethod<void>(SERVICE, "showCover", "(J[B)V", static_cast<jlong>(number),
                                       array.object<jbyteArray>());
}

void showNothing()
{
    QJniObject::callStaticMethod<void>(SERVICE, "showNothing", "()V");
}

} // namespace hearth::music
