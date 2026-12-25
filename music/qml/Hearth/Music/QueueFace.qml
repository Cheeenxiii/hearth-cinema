pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Music

// The songs that come after this one.
Item {
    id: root

    required property Music music
    required property Metrics metrics

    SongAside {
        music: root.music
        metrics: root.metrics
    }

    UiText {
        id: heading

        x: 680 * root.metrics.unit
        y: 100 * root.metrics.unit
        metrics: root.metrics
        textStyle: UiText.Title
        text: qsTr("Up next")
    }

    UiText {
        anchors.left: heading.left
        anchors.top: heading.bottom
        anchors.topMargin: root.metrics.space4
        visible: root.music.upcoming === 0
        metrics: root.metrics
        color: Tokens.textSecondary
        text: qsTr("Nothing comes after this song.")
    }

    ListView {
        id: list

        anchors.left: heading.left
        anchors.leftMargin: -root.metrics.rowPadding
        anchors.top: heading.bottom
        anchors.topMargin: root.metrics.space4
        width: 1120 * root.metrics.unit
        height: 8 * rowHeight
        readonly property real rowHeight: 96 * root.metrics.unit

        clip: true
        interactive: false
        model: root.music.upcoming
        currentIndex: root.music.queueFocus
        // The focused row, with one of context on each side.
        preferredHighlightBegin: rowHeight
        preferredHighlightEnd: height - rowHeight
        highlightRangeMode: ListView.ApplyRange
        highlightMoveDuration: Motion.reduced ? 0 : Tokens.durationBase
        highlightMoveVelocity: -1

        delegate: RowFrame {
            id: row

            required property int index
            readonly property var song: (root.music.song, root.music.shuffled, root.music.upcomingAt(index))
            readonly property bool current: index === root.music.queueFocus

            width: list.width
            height: list.rowHeight
            metrics: root.metrics
            focused: current && !root.music.onRemoval
            selected: current

            Column {
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left
                anchors.leftMargin: row.contentX
                anchors.right: length.left
                anchors.rightMargin: root.metrics.space4

                UiText {
                    width: parent.width
                    elide: Text.ElideRight
                    metrics: root.metrics
                    text: row.song.title ?? ""
                }

                UiText {
                    width: parent.width
                    visible: text !== ""
                    elide: Text.ElideRight
                    metrics: root.metrics
                    textStyle: UiText.Caption
                    color: Tokens.textSecondary
                    text: row.song.artist ?? ""
                }
            }

            UiText {
                id: length

                anchors.right: removal.left
                anchors.rightMargin: root.metrics.space4
                anchors.verticalCenter: parent.verticalCenter
                metrics: root.metrics
                textStyle: UiText.Label
                color: Tokens.textSecondary
                text: row.song.length > 0 ? Clock.time(row.song.length) : ""
                font.features: ({
                        "tnum": 1
                    })
            }

            Rectangle {
                id: removal

                readonly property bool focused: row.current && root.music.onRemoval

                anchors.right: parent.right
                anchors.rightMargin: root.metrics.space3
                anchors.verticalCenter: parent.verticalCenter
                width: 64 * root.metrics.unit
                height: width
                radius: width / 2
                opacity: row.current ? 1 : 0
                color: focused ? Tokens.focusFill : "transparent"
                transform: Lift {
                    target: removal
                    focused: removal.focused
                }

                Icon {
                    anchors.centerIn: parent
                    name: "x"
                    size: root.metrics.chevronSize
                    color: removal.focused ? Tokens.textOnFocus : Tokens.textSecondary
                }
            }
        }
    }
}
