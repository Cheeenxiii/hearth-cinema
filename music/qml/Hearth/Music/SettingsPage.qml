pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    readonly property var server: music.server

    function details(): string {
        if (server.kind === undefined)
            return qsTr("Navidrome, Jellyfin or another music server, on a computer of your home or elsewhere.");
        if (server.trouble !== undefined)
            return Words.trouble(server.trouble) + "\n" + server.address;
        //: %1 is an account, and %2 the address of a server.
        return qsTr("Signed in as %1, at %2.").arg(server.name).arg(server.address);
    }

    UiText {
        id: title

        // After the way back.
        x: root.metrics.marginX + (Touch.used ? 112 * root.metrics.unit : 0)
        y: root.metrics.upright ? 34 * root.metrics.unit : root.metrics.marginTop
        height: (root.metrics.upright ? 88 : 72) * root.metrics.unit
        verticalAlignment: Text.AlignVCenter
        metrics: root.metrics
        textStyle: UiText.Title
        text: qsTr("Settings")
    }

    QuitButton {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        anchors.verticalCenter: title.verticalCenter
        metrics: root.metrics
        onChosen: root.music.quit()
    }

    Column {
        x: root.metrics.lineX
        y: (root.metrics.upright ? 156 : 132) * root.metrics.unit
        width: Math.min(1290 * root.metrics.unit, root.width - 2 * x)
        spacing: root.metrics.space3

        Setting {
            about: Browse.Server
            label: qsTr("Music server")
            details: root.details()
            //: No server is linked yet.
            value: root.server.kind ?? qsTr("Link")
        }

        Setting {
            about: Browse.Device
            visible: root.music.browse.offersDevice === true
            //: The songs in the storage of the phone or of the tablet.
            label: qsTr("Music already here")
            details: qsTr("The system decides whether Hearth Music can play the music that is already here.")
            value: root.music.browse.mayReadDevice ?
            //: Whether the application may read the music that is already here.
            qsTr("Allowed", "music") :
            //: Whether the application may read the music that is already here.
            qsTr("Not allowed", "music")
        }

        Setting {
            about: Browse.Drives
            visible: root.music.browse.offersDrives === true
            label: qsTr("USB drives")
            details: qsTr("The system decides whether Hearth Music can play the music of a drive.")
            value: root.music.browse.mayReadDrives ?
            //: Whether the application may read the USB drives.
            qsTr("Allowed") :
            //: Whether the application may read the USB drives.
            qsTr("Not allowed")
        }

        Setting {
            about: Browse.Updates
            visible: root.music.browse.offersUpdates === true
            //: The newer versions of the application.
            label: qsTr("Updates")
            details: UpdateWords.details()
            value: UpdateWords.state()
        }
    }

    component Setting: Column {
        id: setting

        // A Browse.Setting.
        required property int about
        required property string label
        required property string details
        required property string value

        width: parent.width
        spacing: root.metrics.space2

        SettingRow {
            width: parent.width
            metrics: root.metrics
            label: setting.label
            value: setting.value
            focused: root.music.question === Playing.Nothing && !Updates.open && !Touch.used && root.music.browse.setting === setting.about
            onTapped: root.music.touch(Touching.Setting, setting.about, 0)
        }

        UiText {
            x: root.metrics.rowPadding
            width: parent.width - 2 * x
            bottomPadding: root.metrics.space4
            wrapMode: Text.Wrap
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: setting.details
        }
    }
}
