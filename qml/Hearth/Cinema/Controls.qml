import QtQuick
import Hearth.Design
import Hearth.Cinema

// What is shown over the film: its title and the buttons above the seek bar,
// or the thumbnails while the viewer looks for another place.
Item {
    id: root

    required property Player player
    required property Metrics metrics

    readonly property bool searching: player.target >= 0
    readonly property bool open: player.focus !== Cinema.NoControl
    // The controls have closed over a film that is still paused.
    readonly property bool resting: player.paused && !open && !searching

    // The film stays bright enough to be seen, and the text readable on any
    // picture.
    Rectangle {
        anchors.fill: parent
        opacity: root.open || root.searching ? 1 : root.resting ? 0.7 : 0
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.rgba(0, 0, 0, 0.5)
            }
            GradientStop {
                position: 0.28
                // The time and scene stand higher than the rest.
                color: Qt.rgba(0, 0, 0, root.searching ? 0.5 : 0.18)
            }
            GradientStop {
                position: 0.58
                color: Qt.rgba(0, 0, 0, 0.72)
            }
            GradientStop {
                position: 1
                color: Qt.rgba(0, 0, 0, 0.94)
            }
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    Column {
        x: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: (root.resting ? 110 : 366) * root.metrics.unit
        opacity: root.open || root.resting ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        Text {
            width: root.width - 2 * root.metrics.marginX
            text: root.player.title
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: Tokens.textPrimary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.titleSize
        }

        Text {
            visible: root.player.paused
            text: qsTr("Paused")
            color: Tokens.textSecondary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.labelSize
        }
    }

    ActionButton {
        visible: root.player.seekable
        x: root.metrics.marginX - inset
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 224 * root.metrics.unit
        metrics: root.metrics
        icon: CinemaIcons.path("arrow-counter-clockwise")
        //: Plays the film again from its beginning.
        label: qsTr("Restart")
        focused: root.player.focus === Cinema.Restart
        opacity: root.open ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    ThumbnailStrip {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 224 * root.metrics.unit
        player: root.player
        metrics: root.metrics
        shown: root.searching
    }

    SeekBar {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 104 * root.metrics.unit
        player: root.player
        metrics: root.metrics
        focused: root.searching || root.player.focus === Cinema.Bar
        opacity: root.open || root.searching ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    Hints {
        visible: root.open || root.searching || root.player.failed
        metrics: root.metrics
        accept: {
            if (root.player.failed)
                return "";
            if (root.searching)
                //: Plays the film from the place that was looked for.
                return qsTr("Play from here");
            if (root.player.focus === Cinema.Restart)
                return qsTr("Select");
            return root.player.paused ? qsTr("Play") : qsTr("Pause");
        }
        back: {
            if (root.searching)
                return qsTr("Cancel");
            if (root.player.failed)
                //: Closes the film.
                return qsTr("Leave");
            //: Hides the buttons shown over the film.
            return qsTr("Hide");
        }
    }

    Text {
        anchors.centerIn: parent
        width: root.metrics.readingWidth
        visible: root.player.failed
        text: qsTr("This film can't be played.")
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.headingSize
    }
}
