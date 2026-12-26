import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// A film, and over it what the player shows.
Fading {
    id: root

    required property Player player
    // Only the film fits in the small window over other applications.
    readonly property bool isSmall: PictureInPicture.shown
    // Knows the episodes and the channels; null without titles.
    required property Browser browser

    readonly property WindowMetrics metrics: WindowMetrics {
        // The film leaves the controls all the width of a phone lying down.
        least: 0.47
        viewWidth: controls.width
        viewHeight: controls.height
    }

    // What the small window has to show, as `PictureInPicture.java` numbers it:
    // nothing, a film that plays, or a film that waits.
    readonly property int smallFilm: !shown || player.failed ? 0 : player.paused ? 2 : 1
    readonly property real smallShape: player.shape
    readonly property bool hasPicture: player.visible

    function offerSmallWindow() {
        PictureInPicture.offer(smallFilm, hasPicture, smallShape, qsTr("Play"), qsTr("Pause"));
    }

    Component.onCompleted: offerSmallWindow()
    onSmallFilmChanged: offerSmallWindow()
    onSmallShapeChanged: offerSmallWindow()
    onHasPictureChanged: offerSmallWindow()
    onIsSmallChanged: player.setSmall(isSmall)

    Binding {
        target: root.player
        property: "canShrink"
        value: PictureInPicture.possible
    }

    Connections {
        target: root.player

        function onShrinkAsked() {
            PictureInPicture.enter();
        }
    }

    FrameAnimation {
        running: root.player.ticking
        onTriggered: root.player.tick()
    }

    // A channel goes on, paused or not.
    Timer {
        interval: 1000
        repeat: true
        running: root.player.live && !root.player.ticking
        onTriggered: root.player.tick()
    }

    VideoSurface {
        anchors.fill: parent
    }

    // Until then, the surface may still show the film before.
    Rectangle {
        anchors.fill: parent
        opacity: root.player.visible ? 0 : 1
        color: "black"

        CrossFade on opacity {}
    }

    // A channel can take several seconds, and what comes from a slow server.
    Waiting {
        anchors.centerIn: parent
        expected: root.shown && !root.isSmall && !root.player.failed && (root.player.waiting || !root.player.visible)
        metrics: root.metrics
    }

    Controls {
        id: controls

        visible: !root.isSmall
        anchors.fill: parent
        anchors.leftMargin: SafeArea.left
        anchors.topMargin: SafeArea.top
        anchors.rightMargin: SafeArea.right
        anchors.bottomMargin: SafeArea.bottom
        player: root.player
        browser: root.browser
        metrics: root.metrics
    }
}
