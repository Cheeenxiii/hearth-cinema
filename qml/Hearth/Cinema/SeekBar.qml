pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// Where the film is, with its scenes and, after a jump, the place that was
// watched before; while the viewer looks for another place, that place.
Item {
    id: root

    required property Player player
    required property Metrics metrics
    required property bool focused

    readonly property bool searching: player.target >= 0
    readonly property real place: searching ? player.target : player.position
    // Where the film would go on without the search, or the place before the
    // last jump.
    readonly property real mark: searching ? player.position : player.mark

    function across(position: real): real {
        return player.length > 0 ? track.width * Math.min(1, position / player.length) : 0;
    }

    implicitHeight: track.height + elapsed.height + metrics.space3

    Rectangle {
        id: track

        width: parent.width
        height: 12 * root.metrics.unit
        radius: height / 2
        color: Qt.rgba(1, 1, 1, 0.28)

        Rectangle {
            width: root.across(root.place)
            height: parent.height
            radius: parent.radius
            color: Tokens.focusRing
        }

        Repeater {
            // The first scene starts with the film.
            model: root.player.scenes.filter(start => start > 0)

            delegate: Rectangle {
                required property real modelData

                x: root.across(modelData) - width / 2
                width: 4 * root.metrics.unit
                height: track.height
                color: Tokens.bgBase
            }
        }

        Rectangle {
            visible: root.mark >= 0
            x: root.across(root.mark) - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: 5 * root.metrics.unit
            height: 36 * root.metrics.unit
            radius: width / 2
            color: Tokens.textTertiary
        }

        Rectangle {
            x: root.across(root.place) - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: 42 * root.metrics.unit
            height: width
            radius: width / 2
            color: Tokens.focusRing
            border.color: Tokens.bgBase
            border.width: root.metrics.focusGap
            scale: root.focused ? 1 : 0.7

            Behavior on scale {
                NumberAnimation {
                    duration: Tokens.durationFast
                }
            }
        }
    }

    Text {
        id: elapsed

        anchors.bottom: parent.bottom
        text: root.player.clock(root.place)
        color: Tokens.textSecondary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.labelSize
        font.features: ({
                "tnum": 1
            })
    }

    Text {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        visible: root.player.length > 0
        //: The time left until the end of the film, such as −9:41.
        text: qsTr("−%1").arg(root.player.clock(root.player.length - root.place))
        color: Tokens.textSecondary
        font: elapsed.font
    }
}
