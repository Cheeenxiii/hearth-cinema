pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.settings

    Header {
        id: header

        reader: root.reader
        metrics: root.metrics
        title: qsTr("Settings")
    }

    QuitButton {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        anchors.verticalCenter: header.verticalCenter
        metrics: root.metrics
        onChosen: root.reader.quit()
    }

    Column {
        x: root.metrics.lineX
        y: root.metrics.contentTop
        width: root.metrics.upright ? root.width - 2 * x : Math.min(1290 * root.metrics.unit, root.width - 2 * x)
        spacing: root.metrics.space3

        Setting {
            place: 0
            label: qsTr("Comic server")
            details: {
                if (root.view.server === undefined)
                    return qsTr("Komga, Kavita, Jellyfin or OPDS, on a computer of your home or elsewhere.");
                if (root.view.name === undefined)
                    //: %1 is the address of a server.
                    return qsTr("Linked to %1.").arg(root.view.address);
                //: %1 is an account, and %2 the address of a server.
                return qsTr("Signed in as %1, at %2.").arg(root.view.name).arg(root.view.address);
            }
            //: No server is linked yet.
            value: root.view.server ?? qsTr("Link")
        }

        Setting {
            place: 1
            label: qsTr("Two pages side by side")
            details: qsTr("When the screen is wide enough. Each series can be read otherwise: open the options while you read.")

            Toggle {
                anchors.right: parent?.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.verticalCenter: parent?.verticalCenter
                metrics: root.metrics
                on: root.view.pairs === true
            }
        }

        Setting {
            place: root.view.drives
            visible: place >= 0
            label: qsTr("USB drives")
            details: qsTr("The system decides whether Hearth Reader can show the books of a drive.")
            value: root.view.mayReadDrives ?
            //: Whether the application may read the USB drives.
            qsTr("Allowed") :
            //: Whether the application may read the USB drives.
            qsTr("Not allowed")
        }

        Setting {
            place: root.view.updates
            visible: place >= 0
            //: The newer versions of the application.
            label: qsTr("Updates")
            // The value tells it when there is no other.
            details: Updates.newer === "" ? "" :
            //: %1 is the number of the version.
            qsTr("You have version %1.").arg(Updates.version)
            value: UpdateWords.state()
        }
    }

    component Setting: Column {
        id: setting

        required property int place
        required property string label
        required property string details
        property alias value: line.value
        default property alias end: line.data

        width: parent.width
        spacing: root.metrics.space2

        SettingRow {
            id: line

            width: parent.width
            height: Math.max(implicitHeight, root.metrics.leastTouch)
            metrics: root.metrics
            label: setting.label
            focused: !root.covered && !Touch.used && root.view.focus === setting.place
            onTapped: root.reader.choose(setting.place, 0)
        }

        UiText {
            x: root.metrics.rowPadding
            width: parent.width - 2 * x
            visible: text !== ""
            bottomPadding: root.metrics.space4
            wrapMode: Text.Wrap
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: setting.details
        }
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        hints: [
            {
                button: HintBar.Back,
                label: qsTr("Back")
            },
            {
                button: HintBar.Accept,
                label: root.view.focus !== 1 ? qsTr("Choose") : root.view.pairs === true ? qsTr("Turn off") : qsTr("Turn on")
            }
        ]
    }
}
