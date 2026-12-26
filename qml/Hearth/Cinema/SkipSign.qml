import QtQuick
import Hearth.Design
import Hearth.Cinema

// How far a finger went by tapping a side of the film, on that side.
Item {
    id: root

    required property Player player
    required property Metrics metrics

    // Kept while the sign fades.
    property int seconds: 0

    Binding on seconds {
        when: root.player.skipped !== 0
        value: root.player.skipped
        restoreMode: Binding.RestoreNone
    }

    Rectangle {
        x: (root.seconds < 0 ? 1 : 5) * root.width / 6 - width / 2
        anchors.verticalCenter: parent.verticalCenter
        width: 180 * root.metrics.unit
        height: width
        radius: width / 2
        color: Qt.rgba(0, 0, 0, 0.6)
        opacity: root.player.skipped !== 0 ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        UiText {
            anchors.centerIn: parent
            text: {
                if (root.seconds < 0)
                    //: Seconds gone back in the film, such as −20 s.
                    return qsTr("−%1 s").arg(-root.seconds);
                //: Seconds gone on in the film, such as +20 s.
                return qsTr("+%1 s").arg(root.seconds);
            }
            metrics: root.metrics
            textStyle: UiText.Title
            font.features: ({
                    "tnum": 1
                })
        }
    }
}
