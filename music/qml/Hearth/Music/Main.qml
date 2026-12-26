import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What there is to play, the song that plays, and what stands over them.
Item {
    id: root

    required property Music music

    readonly property WindowMetrics metrics: WindowMetrics {
        // Of what the bars of the system leave.
        viewWidth: root.width - SafeArea.left - SafeArea.right
        viewHeight: root.height - SafeArea.top - SafeArea.bottom
    }
    // What plays is laid out for 16:9 when it lies down: a window that is higher, as
    // that of a tablet, leaves some room over it and under it.
    readonly property WindowMetrics playerMetrics: WindowMetrics {
        viewWidth: root.metrics.viewWidth
        viewHeight: root.upright ? root.metrics.viewHeight : Math.min(root.metrics.viewHeight, viewWidth * 9 / 16)
    }
    // What stands at the bottom of an upright window, one over the other.
    readonly property real menuHeight: onMenu ? menu.footHeight : 0
    readonly property real barHeight: menuHeight + (bar.wanted ? bar.height + metrics.space3 : 0)
    // What a page leaves at its bottom.
    readonly property real footHeight: {
        if (!metrics.upright)
            return 110 * metrics.unit;
        return barHeight + (Touch.used ? 0 : 100 * metrics.unit) + metrics.space5;
    }
    readonly property bool upright: metrics.upright
    readonly property var browse: music.browse
    // The page of the menu is seen, or what tells that there is nothing to play.
    readonly property bool onMenu: !music.onPlayer && !music.typing && browse.leaf === Browse.Nothing
    // All that can bring some music has answered.
    readonly property bool settled: music.ready && !music.awaitingServer
    // Something stands over the pages.
    readonly property bool covered: music.question !== Playing.Nothing || options.shown || Updates.open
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
        case Qt.Key_Tab:
            return Playing.Menu;
        default:
            return -1;
        }
    }

    onUprightChanged: music.setUpright(upright)
    Component.onCompleted: music.setUpright(upright)

    focus: true
    Keys.onPressed: event => {
        if (Updates.open) {
            if (!event.isAutoRepeat)
                Updates.press(event.key);
            return;
        }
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
            if (!root.music.typing && !root.covered)
                push.play(direction);
        }
    }

    FrameAnimation {
        running: root.music.ticking
        onTriggered: root.music.tick()
    }

    Rectangle {
        anchors.fill: parent
        color: Tokens.bgBase
    }

    Backdrop {
        anchors.fill: parent
        cover: root.music.song.cover ?? ""
        visible: opacity > 0
        opacity: root.music.onPlayer ? 1 : 0

        CrossFade on opacity {}
    }

    Item {
        anchors.fill: parent
        enabled: !root.covered
        transform: Nudge {
            id: push

            metrics: root.metrics
        }

        Scene {
            id: home

            shown: root.onSection && root.browse.section === Browse.Home
            sourceComponent: HomePage {
                kept: home.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            id: albums

            shown: root.onSection && root.browse.section === Browse.Albums
            sourceComponent: AlbumsPage {
                kept: albums.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            id: artists

            shown: root.onSection && root.browse.section === Browse.Artists
            sourceComponent: ArtistsPage {
                kept: artists.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            id: playlists

            shown: root.onSection && root.browse.section === Browse.Playlists
            sourceComponent: PlaylistsPage {
                kept: playlists.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            id: finding

            shown: root.onSection && root.browse.section === Browse.Search
            sourceComponent: SearchPage {
                kept: finding.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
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
            id: ofArtist

            shown: !root.music.onPlayer && root.browse.leaf === Browse.Artist
            onTop: true
            about: root.browse.artist ?? -1
            sourceComponent: AlbumsPage {
                kept: ofArtist.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
                artist: root.browse.artist ?? -1
            }
        }

        Scene {
            id: ofAlbum

            shown: !root.music.onPlayer && root.browse.leaf === Browse.Album
            onTop: true
            about: root.browse.album ?? -1
            sourceComponent: AlbumPage {
                kept: ofAlbum.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            id: ofPlaylist

            shown: !root.music.onPlayer && root.browse.leaf === Browse.Playlist
            onTop: true
            about: root.browse.playlist ?? -1
            sourceComponent: PlaylistPage {
                kept: ofPlaylist.kept
                footHeight: root.footHeight
                music: root.music
                metrics: root.metrics
            }
        }

        Scene {
            shown: root.music.onPlayer && root.music.face === Playing.Cover
            metrics: root.playerMetrics
            sourceComponent: CoverFace {
                music: root.music
                metrics: root.playerMetrics
            }
        }

        Scene {
            shown: root.music.onPlayer && root.music.face === Playing.Words
            metrics: root.playerMetrics
            sourceComponent: WordsFace {
                music: root.music
                metrics: root.playerMetrics
            }
        }

        Scene {
            shown: root.music.onPlayer && root.music.face === Playing.Queue
            metrics: root.playerMetrics
            sourceComponent: QueueFace {
                music: root.music
                metrics: root.playerMetrics
            }
        }
    }

    // What there is to play leaves under it, and the hints are read over it.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: root.upright ? root.footHeight + SafeArea.bottom : 140 * root.metrics.unit
        visible: opacity > 0
        // A finger sees what goes by up to the edge of an upright window.
        opacity: root.music.onPlayer || root.upright && Touch.used ? 0 : 1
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

    // Off the bars of the system.
    component Inset: Item {
        anchors.fill: parent
        anchors.leftMargin: SafeArea.left
        anchors.topMargin: SafeArea.top
        anchors.rightMargin: SafeArea.right
        anchors.bottomMargin: SafeArea.bottom
    }

    Inset {
        HomeMenu {
            id: menu

            // The page that it is over.
            readonly property Scene page: [home, albums, artists, playlists].find(page => page.shown) ?? null

            metrics: root.metrics
            music: root.music
            upright: root.upright
            scrolled: page?.item?.scrolled ?? 0
            visible: opacity > 0
            opacity: root.onMenu ? 1 : 0

            CrossFade on opacity {}
        }

        PlayingBar {
            id: bar

            // Not as it leaves.
            enabled: wanted

            readonly property bool wanted: !root.music.onPlayer && !root.music.typing && root.music.song.title !== undefined

            x: root.metrics.marginX
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.menuHeight + (root.upright ? root.metrics.space3 : root.metrics.space4)
            music: root.music
            metrics: root.metrics
            visible: opacity > 0
            // The hints of a question are there in an upright window.
            opacity: wanted && !(root.upright && (root.music.question !== Playing.Nothing || Updates.open)) ? 1 : 0

            CrossFade on opacity {}
        }

        Notice {
            x: root.metrics.marginX
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.menuHeight + (root.upright ? root.metrics.space3 : root.metrics.space4)
            music: root.music
            metrics: root.metrics
        }
    }

    Scene {
        shown: root.music.typing
        sourceComponent: AskingPage {
            music: root.music
            metrics: root.metrics
        }
    }

    // Where the pages are, in the middle of a window wider than 16:9.
    component Middle: Item {
        property WindowMetrics metrics: root.metrics

        x: SafeArea.left + (metrics.viewWidth - width) / 2
        y: SafeArea.top + (root.metrics.viewHeight - height) / 2
        width: Math.min(metrics.viewWidth, height * 16 / 9)
        height: metrics.viewHeight
    }

    // What fills the window, there as long as it is seen. It leaves faster than it
    // comes, and as a still picture: what it was bound to is already about the next
    // one.
    component Scene: Item {
        id: scene

        required property bool shown
        // It stands over a page of the menu: once closed, another one takes its place.
        property bool onTop: false
        // Which album, artist or playlist it shows, or -1.
        property int about: -1
        // How far down a finger left it, or -1.
        property real kept: -1
        property alias sourceComponent: loader.sourceComponent
        property alias item: loader.item
        property alias metrics: middle.metrics

        function follow() {
            fade.to = shown ? 1 : 0;
            fade.duration = shown ? Tokens.durationSlow : Tokens.durationFast;
            fade.easing.type = shown ? Tokens.easingMove : Tokens.easingExit;
            fade.restart();
        }

        onAboutChanged: kept = -1
        onShownChanged: {
            if (!Touch.used || !shown && onTop && !root.music.onPlayer)
                kept = -1;
            else if (!shown)
                kept = item?.scrolled ?? -1;
            follow();
        }
        Component.onCompleted: {
            if (shown)
                follow();
        }

        anchors.fill: parent
        opacity: 0
        visible: opacity > 0
        layer.enabled: true
        layer.live: shown

        Middle {
            id: middle

            Loader {
                id: loader

                anchors.fill: parent
                active: scene.shown || scene.opacity > 0
            }
        }

        NumberAnimation {
            id: fade

            target: scene
            property: "opacity"
        }
    }

    Inset {
        Waiting {
            anchors.centerIn: parent
            metrics: root.metrics
            expected: root.onMenu && !root.onSection && !root.settled
        }

        NoMusic {
            anchors.centerIn: parent
            width: parent.width - 2 * root.metrics.marginX
            visible: root.onMenu && !root.onSection && root.settled
            music: root.music
            metrics: root.metrics
        }
    }

    Middle {
        BackButton {
            implicitHeight: (root.upright || disc ? 88 : 60) * root.metrics.unit
            metrics: root.metrics
            wanted: !root.music.typing && (root.music.onPlayer || root.browse.leaf !== Browse.Nothing)
            overPicture: root.music.onPlayer
            onChosen: root.music.goBack()
        }
    }

    OptionsPanel {
        id: options

        anchors.fill: parent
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
        onTapped: answer => root.music.touch(Touching.Answer, answer, 0)

        Connections {
            target: root.music
            enabled: question.shown

            function onNudged(direction) {
                question.nudge(direction);
            }
        }
    }

    Inset {
        Hints {
            visible: !Touch.used && !root.covered
            footHeight: root.upright ? root.barHeight : 0
            music: root.music
            metrics: root.metrics
        }

        Question {
            about: Playing.Quitting
            title: qsTr("Quit Hearth Music?")
            details: root.music.playing ? qsTr("The music stops.") : ""
            answers: [qsTr("Cancel"), qsTr("Quit")]
        }

        Question {
            about: Playing.ReadingDevice
            //: The songs in the storage of the phone or of the tablet.
            title: qsTr("Play the music that is already here?")
            details: qsTr("Then allow Hearth Music to access your music when the system asks.")
            answers: [qsTr("Not now"),
                //: Lets the application read the music.
                qsTr("Allow")]
        }

        Question {
            about: Playing.OpeningDrives
            title: qsTr("Play the music of this USB drive?")
            details: qsTr("Then allow Hearth Music to access files, in the settings that open.")
            answers: [qsTr("Not now"),
                //: Lets the application read the drive.
                qsTr("Allow")]
        }

        Question {
            about: Playing.SigningOut
            title: qsTr("Sign out of your server?")
            details: root.music.server.plays ? qsTr("The music stops. It stays on the server.") : qsTr("Your music stays on the server.")
            answers: [qsTr("Cancel"), qsTr("Sign out")]
        }

        Question {
            about: Playing.RemovingDownloads
            title: qsTr("Remove the download of %n song(s)?", "", root.music.removed)
            details: qsTr("To listen away from home, download again.")
            answers: [qsTr("Cancel"),
                //: Removes the download.
                qsTr("Remove")]
        }

        UpdatesDialog {
            application: "Hearth Music"
            metrics: root.metrics
            buttonLabels: root.music.buttonLabels
            confirmsRight: root.music.confirmsRight
        }

        UpdateNotice {
            anchors.right: parent.right
            anchors.rightMargin: root.metrics.marginX
            y: 146 * root.metrics.unit
            atHome: root.onMenu && root.browse.section === Browse.Home && !root.covered
            metrics: root.metrics
        }
    }
}
