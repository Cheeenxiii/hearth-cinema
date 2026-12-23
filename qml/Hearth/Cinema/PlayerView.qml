import QtQuick
import Hearth.Design
import Hearth.Cinema

// A film, and over it what the player shows.
Item {
    id: root

    required property Player player

    // The keys stand for the buttons of a controller.
    function button(key: int): int {
        switch (key) {
        case Qt.Key_Up:
            return Cinema.Up;
        case Qt.Key_Down:
            return Cinema.Down;
        case Qt.Key_Left:
            return Cinema.Left;
        case Qt.Key_Right:
            return Cinema.Right;
        case Qt.Key_Return:
            return Cinema.Confirm;
        case Qt.Key_Escape:
            return Cinema.Back;
        default:
            return -1;
        }
    }

    focus: true
    Keys.onPressed: event => {
        const pressed = button(event.key);
        if (pressed >= 0 && !event.isAutoRepeat)
            player.press(pressed);
    }
    Keys.onReleased: event => {
        const released = button(event.key);
        if (released >= 0 && !event.isAutoRepeat)
            player.release(released);
    }

    FrameAnimation {
        running: root.player.ticking
        onTriggered: root.player.tick()
    }

    VideoSurface {
        anchors.fill: parent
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
