import QtQuick
import Hearth.Design
import Hearth.Cinema

// A film, and over it what the player shows.
Item {
    id: root

    required property Player player

    FrameAnimation {
        running: root.player.ticking
        onTriggered: root.player.tick()
    }

    VideoSurface {
        anchors.fill: parent
    }

    // Until then, the surface may still show the film before.
    Rectangle {
        anchors.fill: parent
        visible: !root.player.visible
        color: "black"
    }

    Controls {
        anchors.fill: parent
        player: root.player
        metrics: Metrics {
            viewHeight: root.height
            uiScale: 1
        }
    }
}
