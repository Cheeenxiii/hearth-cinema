import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// A picture of the film, grey until it is made. One whose index changes keeps
// the picture it has until the next one is loaded.
Item {
    id: root

    required property int index
    required property Player player
    required property Metrics metrics
    required property bool chosen

    // Never the picture of another place, when this one is not made.
    function look(): void {
        picture.source = player.hasThumbnail(index) ? "image://thumbnail/" + index : "";
    }

    opacity: chosen ? 1 : 0.62
    scale: chosen ? 1 : 0.8

    Component.onCompleted: look()
    onIndexChanged: look()

    Behavior on scale {
        NumberAnimation {
            duration: Tokens.durationFast
        }
    }

    Connections {
        target: root.player

        function onThumbnailMade(index: int) {
            if (index === root.index)
                root.look();
        }
    }

    Rounded {
        anchors.fill: parent
        radius: root.metrics.radiusMedium

        Rectangle {
            anchors.fill: parent
            color: Tokens.bgElevated
        }

        Image {
            id: picture

            anchors.fill: parent
            asynchronous: true
            // Another film has others at the same addresses.
            cache: false
            retainWhileLoading: true
            fillMode: Image.PreserveAspectCrop
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -(root.metrics.focusGap + root.metrics.focusRingWidth)
        visible: root.chosen && !Touch.used
        radius: root.metrics.radiusMedium - anchors.margins
        color: "transparent"
        border.color: Tokens.focusRing
        border.width: root.metrics.focusRingWidth
    }
}
