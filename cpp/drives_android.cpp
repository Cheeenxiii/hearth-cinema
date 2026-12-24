#include "hearth-cinema/drives_android.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJniArray>
#include <QtCore/QJniObject>

namespace hearth::cinema {

namespace {

QJniObject ofActivity()
{
    const QJniObject activity = QNativeInterface::QAndroidApplication::context();
    return activity.callObjectMethod("drives", "()Lio/github/hearth_console/hearth_cinema/Drives;");
}

} // namespace

rust::Vec<rust::String> drives()
{
    const QJniObject paths = ofActivity().callObjectMethod("plugged", "()[Ljava/lang/String;");
    rust::Vec<rust::String> drives;
    for (const QString &path : QJniArray<QString>(paths).toContainer()) {
        drives.push_back(path.toStdString());
    }
    return drives;
}

bool canReadDrives()
{
    return ofActivity().callMethod<jboolean>("canBeRead");
}

bool canAskForDrives()
{
    return ofActivity().callMethod<jboolean>("canBeAskedFor");
}

void askForDrives()
{
    QNativeInterface::QAndroidApplication::runOnAndroidMainThread([] { ofActivity().callMethod<void>("ask"); });
}

} // namespace hearth::cinema
