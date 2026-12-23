pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The pictures of the film around the place the viewer is looking for, with
// its time and scene above.
Item {
    id: root

    required property Player player
    required property Metrics metrics
    required property bool shown

    readonly property int scene: shown ? player.sceneAt(player.target) : 0
    readonly property real thumbnailWidth: 480 * metrics.unit

    height: 270 * metrics.unit
    opacity: shown ? 1 : 0

    Behavior on opacity {
        NumberAnimation {
            duration: Tokens.durationBase
        }
    }

    ListView {
        id: list

        anchors.fill: parent
        orientation: ListView.Horizontal
        interactive: false
        model: root.player.thumbnailCount
        // Neighbours are drawn smaller, which leaves the space between them.
        spacing: -34 * root.metrics.unit
        preferredHighlightBegin: (width - root.thumbnailWidth) / 2
        preferredHighlightEnd: preferredHighlightBegin + root.thumbnailWidth
        highlightRangeMode: ListView.StrictlyEnforceRange
        highlightMoveDuration: root.opacity > 0 ? Tokens.durationFast : 0

        delegate: Thumbnail {
            width: root.thumbnailWidth
            height: list.height
            z: chosen ? 1 : 0
            player: root.player
            metrics: root.metrics
            chosen: ListView.isCurrentItem
        }

        Binding on currentIndex {
            when: root.shown
            value: root.player.thumbnailAt(root.player.target)
            restoreMode: Binding.RestoreNone
        }
    }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.top
        anchors.bottomMargin: root.metrics.space4

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.shown ? root.player.clock(root.player.target) : ""
            color: Tokens.textPrimary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.titleSize
            font.features: ({
                    "tnum": 1
                })
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: root.scene > 0
            //: %1 is the number of the scene, or chapter, in the film.
            text: qsTr("Scene %1").arg(root.scene)
            color: Tokens.textSecondary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.labelSize
        }
    }
}
