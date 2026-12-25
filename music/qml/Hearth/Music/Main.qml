import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What there is to play, the song that plays, and what stands over them.
Item {
    id: root

    required property Music music

    readonly property Metrics metrics: Metrics {
        viewHeight: root.height
        // On a screen taller than 16:9, it is the width that counts.
        uiScale: Math.min(1, root.width / root.height * 9 / 16)
    }
    readonly property var browse: music.browse
    // The page of the menu is seen, or what tells that there is nothing to play.
    readonly property bool onMenu: !music.onPlayer && !music.typing && browse.leaf === Browse.Nothing
    // All that can bring some music has answered.
    readonly property bool settled: music.ready && !music.awaitingServer
    readonly property bool onSection: onMenu && browse.pages > 0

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
        if (music.typing) {
            if (!event.isAutoRepeat)
                music.typeKey(event.key, event.text, true);
            return;
        }
        const pressed = button(event.key);
        if (pressed >= 0 && !event.isAutoRepeat)
            music.press(pressed);
    }
    Keys.onReleased: event => {
        if (music.typing && !event.isAutoRepeat)
            music.typeKey(event.key, event.text, false);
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
            if (!root.music.typing && root.music.question === Playing.Nothing)
                push.play(direction);
        }
    }

    FrameAnimation {
        running: root.music.ticking
        onTriggered: root.music.tick()
    }

    Backdrop {
        anchors.fill: parent
        cover: {
            if (root.music.onPlayer)
                return root.music.song.cover ?? "";
            if (root.browse.leaf === Browse.Album)
                return (root.music.edition, root.music.albumAt(root.browse.album)).cover ?? "";
            return root.rested;
        }
    }

    // The colours follow the album that the home tells about once the focus rests.
    property string rested
    readonly property string featured: browse.featured.cover ?? ""

    onFeaturedChanged: resting.restart()

    Timer {
        id: resting

        interval: Tokens.durationSlow
        running: true
        onTriggered: root.rested = root.featured
    }

    Item {
        anchors.fill: parent
        transform: Nudge {
            id: push

            metrics: root.metrics
        }

        HomeMenu {
            width: parent.width
            metrics: root.metrics
            music: root.music
            visible: opacity > 0
            opacity: root.onMenu ? 1 : 0

            CrossFade on opacity {}
        }

        Scene {
            shown: root.onSection && root.browse.section === Browse.Home
            sourceComponent: HomePage {
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: root.onSection && root.browse.section === Browse.Albums
            sourceComponent: AlbumsPage {
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: root.onSection && root.browse.section === Browse.Artists
            sourceComponent: Item {
                ArtistsPage {
                    anchors.fill: parent
                    anchors.topMargin: 110 * root.metrics.unit
                    anchors.bottomMargin: 110 * root.metrics.unit
                    music: root.music
                    metrics: root.metrics
                }
            }
        }

        Scene {
            shown: !root.music.onPlayer && !root.music.typing && root.browse.leaf === Browse.Settings
            sourceComponent: SettingsPage {
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: !root.music.onPlayer && root.browse.leaf === Browse.Artist
            sourceComponent: AlbumsPage {
                music: root.music
                metrics: root.metrics
                artist: root.browse.artist ?? -1
            }
        }

        Scene {
            shown: !root.music.onPlayer && root.browse.leaf === Browse.Album
            sourceComponent: AlbumPage {
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: root.music.onPlayer && root.music.face === Playing.Cover
            sourceComponent: CoverFace {
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: root.music.onPlayer && root.music.face === Playing.Words
            sourceComponent: WordsFace {
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: root.music.onPlayer && root.music.face === Playing.Queue
            sourceComponent: QueueFace {
                music: root.music
                metrics: root.metrics
            }
        }
    }

    // What there is to play leaves under it, and the hints are read over it.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 140 * root.metrics.unit
        visible: opacity > 0
        opacity: root.music.onPlayer ? 0 : 1
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.alpha(Tokens.bgBase, 0)
            }
            GradientStop {
                position: 0.3
                color: Tokens.bgBase
            }
        }

        CrossFade on opacity {}
    }

    PlayingBar {
        x: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.metrics.space4
        music: root.music
        metrics: root.metrics
        visible: opacity > 0
        opacity: !root.music.onPlayer && !root.music.typing && root.music.song.title !== undefined ? 1 : 0

        CrossFade on opacity {}
    }

    Scene {
        shown: root.music.typing
        sourceComponent: AskingPage {
            music: root.music
            metrics: root.metrics
        }
    }

    // What fills the window, there as long as it is seen. It leaves faster than it
    // comes, and as a still picture: what it was bound to is already about the next
    // one.
    component Scene: Loader {
        id: loader

        required property bool shown

        function follow() {
            fade.to = shown ? 1 : 0;
            fade.duration = shown ? Tokens.durationSlow : Tokens.durationFast;
            fade.easing.type = shown ? Tokens.easingMove : Tokens.easingExit;
            fade.restart();
        }

        onShownChanged: follow()
        Component.onCompleted: {
            if (shown)
                follow();
        }

        // On a wider screen, in the middle.
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width, parent.height * 16 / 9)
        height: parent.height
        active: shown || opacity > 0
        opacity: 0
        visible: opacity > 0
        layer.enabled: true
        layer.live: shown

        NumberAnimation {
            id: fade

            target: loader
            property: "opacity"
        }
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.onMenu && !root.onSection && !root.settled
    }

    NoMusic {
        anchors.centerIn: parent
        width: root.width - 2 * root.metrics.marginX
        visible: root.onMenu && !root.onSection && root.settled
        music: root.music
        metrics: root.metrics
    }

    Hints {
        visible: root.music.question === Playing.Nothing
        music: root.music
        metrics: root.metrics
    }

    component Question: QuestionDialog {
        id: question

        // A Playing.Question.
        required property int about

        metrics: root.metrics
        buttonLabels: root.music.buttonLabels
        confirmsRight: root.music.confirmsRight
        shown: root.music.question === about
        focusIndex: root.music.questionFocus

        Connections {
            target: root.music
            enabled: question.shown

            function onNudged(direction) {
                question.nudge(direction);
            }
        }
    }

    Question {
        about: Playing.Quitting
        title: qsTr("Quit Hearth Music?")
        details: qsTr("The music stops.")
        answers: [qsTr("Cancel"), qsTr("Quit")]
    }

    Question {
        about: Playing.SigningOut
        title: qsTr("Sign out of your server?")
        details: root.music.server.plays ? qsTr("The music stops. It stays on the server.") : qsTr("Your music stays on the server.")
        answers: [qsTr("Cancel"), qsTr("Sign out")]
    }
}
