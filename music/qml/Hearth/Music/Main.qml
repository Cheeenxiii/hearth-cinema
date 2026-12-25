import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The song that plays, and what stands over it.
Item {
    id: root

    required property Music music

    readonly property Metrics metrics: Metrics {
        viewHeight: root.height
        // On a screen taller than 16:9, it is the width that counts.
        uiScale: Math.min(1, root.width / root.height * 9 / 16)
    }
    readonly property bool silent: music.ready && music.song.title === undefined

    // The keys stand for the buttons of a controller.
    function button(key: int): int {
        switch (key) {
        case Qt.Key_Up:
            return Playing.Up;
        case Qt.Key_Down:
            return Playing.Down;
        case Qt.Key_Left:
            return Playing.Left;
        case Qt.Key_Right:
            return Playing.Right;
        case Qt.Key_Return:
            return Playing.Confirm;
        case Qt.Key_Escape:
            return Playing.Back;
        case Qt.Key_Space:
            return Playing.Action;
        default:
            return -1;
        }
    }

    focus: true
    Keys.onPressed: event => {
        const pressed = button(event.key);
        if (pressed >= 0 && !event.isAutoRepeat)
            music.press(pressed);
    }
    Keys.onReleased: event => {
        const released = button(event.key);
        if (released >= 0 && !event.isAutoRepeat)
            music.release(released);
    }

    Window.onActiveChanged: {
        if (!Window.active)
            music.letKeysGo();
    }

    Connections {
        target: root.music

        function onConfirmed() {
            Motion.pressed();
        }

        function onNudged(direction) {
            if (root.music.quitting)
                question.nudge(direction);
            else
                push.play(direction);
        }
    }

    FrameAnimation {
        running: root.music.ticking
        onTriggered: root.music.tick()
    }

    Backdrop {
        anchors.fill: parent
        cover: root.music.song.cover ?? ""
    }

    Item {
        anchors.fill: parent
        transform: Nudge {
            id: push

            metrics: root.metrics
        }

        Face {
            face: Playing.Cover
            shown: root.music.face === face && root.music.song.title !== undefined
            sourceComponent: CoverFace {
                music: root.music
                metrics: root.metrics
            }
        }

        Face {
            face: Playing.Words
            sourceComponent: WordsFace {
                music: root.music
                metrics: root.metrics
            }
        }

        Face {
            face: Playing.Queue
            sourceComponent: QueueFace {
                music: root.music
                metrics: root.metrics
            }
        }
    }

    // One of the faces, there as long as it is seen. It leaves as a still picture:
    // what it was bound to is already about the next one.
    component Face: Loader {
        id: loader

        required property int face
        property bool shown: root.music.face === face

        // On a wider screen, in the middle.
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width, parent.height * 16 / 9)
        height: parent.height
        active: shown || opacity > 0
        opacity: shown ? 1 : 0
        visible: opacity > 0
        layer.enabled: opacity < 1
        layer.live: shown

        Behavior on opacity {
            NumberAnimation {
                duration: loader.shown ? Tokens.durationSlow : Tokens.durationFast
                easing.type: loader.shown ? Tokens.easingMove : Tokens.easingExit
            }
        }
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: !root.music.ready
    }

    UiText {
        anchors.centerIn: parent
        visible: root.silent
        metrics: root.metrics
        color: Tokens.textSecondary
        text: qsTr("There is no music here.")
    }

    Hints {
        visible: !root.music.quitting
        music: root.music
        metrics: root.metrics
        silent: root.silent
    }

    QuestionDialog {
        id: question

        metrics: root.metrics
        buttonLabels: root.music.buttonLabels
        confirmsRight: root.music.confirmsRight
        shown: root.music.quitting
        focusIndex: root.music.quitFocus
        title: qsTr("Quit Hearth Music?")
        details: qsTr("The music stops.")
        answers: [qsTr("Cancel"), qsTr("Quit")]
    }
}
