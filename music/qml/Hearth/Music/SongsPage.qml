pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Songs that go together: their cover, what to do with them, and each of them under
// both. All of it scrolls.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics
    // What stands over the page at the bottom.
    required property real footHeight
    // How far down a finger left it, or -1 to open it on what has the focus.
    required property real kept
    readonly property real scrolled: songs.contentY - songs.originY
    // How far down it stays while its songs and what tells about them come, or -1 when
    // it goes by itself.
    property real held: -1

    readonly property var browse: music.browse
    // One of the buttons has the focus, and not a song.
    readonly property bool atTop: browse.spot !== Browse.Song
    required property string title
    required property string about
    required property int count
    required property Component cover
    required property Component delegate
    property real rowHeight: Math.max(metrics.rowHeight, metrics.touchTarget)

    function stay() {
        if (held >= 0 && !rise.running)
            songs.contentY = songs.originY + held;
    }

    onAtTopChanged: {
        held = atTop ? 0 : -1;
        if (atTop)
            rise.restart();
    }

    Connections {
        target: Touch

        // A finger may have left the buttons out of sight.
        function onUsedChanged() {
            if (Touch.used)
                return;
            root.held = root.atTop ? 0 : -1;
            if (root.atTop)
                rise.restart();
        }
    }

    // It opens where it was left, and does not go there.
    Component.onCompleted: {
        rise.stop();
        held = kept >= 0 ? kept : atTop ? 0 : -1;
        if (held < 0)
            songs.positionViewAtIndex(songs.place, ListView.Center);
    }

    FocusList {
        id: songs

        x: root.metrics.marginX - root.metrics.rowPadding
        width: parent.width - 2 * x
        height: parent.height
        bottomMargin: root.footHeight + root.metrics.space5
        entries: root.count
        place: Math.max(0, root.browse.song ?? 0)
        highlightRangeMode: root.atTop ? ListView.NoHighlightRange : ListView.ApplyRange
        // Out of the shade.
        preferredHighlightBegin: 150 * root.metrics.unit
        preferredHighlightEnd: height - bottomMargin - root.rowHeight
        delegate: root.delegate
        // The list moves when its songs come, or when what tells about them grows.
        onMovementStarted: root.held = -1
        onCountChanged: Qt.callLater(root.stay)
        onOriginYChanged: Qt.callLater(root.stay)

        NumberAnimation on contentY {
            id: rise

            running: false
            to: songs.originY
            duration: Tokens.durationSlow
            easing.type: Tokens.easingMove
        }

        header: Item {
            width: songs.width
            height: Math.max(cover.y + cover.height, actions.y + actions.height) + root.metrics.space5

            Loader {
                id: cover

                x: root.metrics.rowPadding
                y: (root.metrics.upright ? 156 : 132) * root.metrics.unit
                width: (root.metrics.upright ? 340 : 360) * root.metrics.unit
                height: width
                sourceComponent: root.cover
            }

            Column {
                id: about

                anchors.left: cover.right
                anchors.leftMargin: root.metrics.upright ? root.metrics.space5 : root.metrics.space6
                anchors.right: parent.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.top: cover.top
                spacing: root.metrics.space2

                UiText {
                    width: parent.width
                    metrics: root.metrics
                    textStyle: root.metrics.upright ? UiText.Title : UiText.Display
                    wrapMode: Text.Wrap
                    maximumLineCount: root.metrics.upright ? 3 : 2
                    elide: Text.ElideRight
                    text: root.title
                }

                UiText {
                    width: parent.width
                    metrics: root.metrics
                    textStyle: UiText.Caption
                    color: Tokens.textSecondary
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    text: root.about
                }
            }

            ActionStack {
                id: actions

                // Under the cover in an upright window, and else beside it.
                x: root.metrics.upright ? cover.x : about.x
                y: root.metrics.upright ? Math.max(cover.y + cover.height, about.y + about.height) + root.metrics.space5 : cover.y + cover.height - height
                width: about.x + about.width - x
                metrics: root.metrics
                actions: [
                    {
                        icon: Icons.path("play"),
                        label: qsTr("Listen")
                    },
                    {
                        icon: KitIcons.path("shuffle"),
                        label: qsTr("Shuffle")
                    },
                    {
                        icon: KitIcons.path("dots-three"),
                        //: Opens what else can be done with an album.
                        label: qsTr("More")
                    }
                ]
                focusIndex: root.atTop && !Touch.used ? [Browse.Listen, Browse.Shuffle, Browse.More].indexOf(root.browse.spot) : -1
                onChosen: index => root.music.touch([Touching.Listen, Touching.Mix, Touching.More][index], 0, 0)
            }
        }
    }

    TopShade {
        metrics: root.metrics
        scrolled: root.scrolled
    }
}
