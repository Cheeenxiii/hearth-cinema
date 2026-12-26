pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The songs that come after this one.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    SongStrip {
        visible: root.metrics.upright
        music: root.music
        metrics: root.metrics
    }

    SongAside {
        visible: !root.metrics.upright
        music: root.music
        metrics: root.metrics
    }

    UiText {
        id: heading

        x: root.metrics.upright ? root.metrics.marginX : 680 * root.metrics.unit
        y: (root.metrics.upright ? 170 : 100) * root.metrics.unit
        metrics: root.metrics
        textStyle: UiText.Title
        text: qsTr("Up next")
    }

    UiText {
        anchors.left: heading.left
        anchors.top: heading.bottom
        anchors.topMargin: root.metrics.space4
        visible: list.count === 0
        metrics: root.metrics
        color: Tokens.textSecondary
        text: qsTr("The queue is empty.")
    }

    // Rows of one height, of which only those that are seen exist: a queue can hold
    // all that the listener has, and changes under the focus.
    Flickable {
        id: list

        readonly property int count: root.music.upcoming
        readonly property int focusIndex: root.music.queueFocus
        readonly property real rowHeight: Math.max(96 * root.metrics.unit, root.metrics.touchTarget)
        // A finger has no hints: the rows of an upright window go to its bottom.
        readonly property bool whole: root.metrics.upright && Touch.used
        // As many as fit over the hints.
        readonly property int seen: Math.max(1, Math.floor((root.height - y - 110 * root.metrics.unit) / rowHeight))
        // Of the song that plays.
        readonly property int place: root.music.song.place ?? 0
        property int lastPlace: place
        // The first row that is seen, once they have slid.
        property int first: 0
        readonly property int firstSeen: Math.max(0, Math.floor(contentY / rowHeight))

        // Leaves one row of context on each side of the focus. What a finger touches
        // stays where it is.
        function follow() {
            if (Touch.used)
                return;
            const near = Math.min(Math.max(first, focusIndex + 2 - seen), focusIndex - 1);
            const next = Math.max(0, Math.min(near, count - seen));
            if (next === first)
                return;
            first = next;
            slide.restart();
        }

        anchors.left: heading.left
        anchors.leftMargin: -root.metrics.rowPadding
        anchors.top: heading.bottom
        anchors.topMargin: root.metrics.space4
        width: root.metrics.upright ? parent.width - 2 * x : 1120 * root.metrics.unit
        height: whole ? root.height - y : seen * rowHeight
        contentHeight: count * rowHeight
        bottomMargin: whole ? root.metrics.space5 : 0
        interactive: Touch.used
        boundsBehavior: Flickable.DragOverBounds
        boundsMovement: Flickable.StopAtBounds
        contentItem.transform: Stretch {
            view: list
        }
        clip: true
        // The songs before the one that starts leave the queue. Those that a finger
        // looks at stay where they are, unless the queue starts again.
        onPlaceChanged: {
            if (Touch.used) {
                const last = Math.max(0, contentHeight + bottomMargin - height);
                const moved = contentY - (place - lastPlace) * rowHeight;
                contentY = place < lastPlace - 1 ? 0 : Math.max(0, Math.min(moved, last));
            }
            lastPlace = place;
        }
        onFocusIndexChanged: follow()
        onCountChanged: follow()

        Glide {
            view: list
        }

        NumberAnimation {
            id: slide

            target: list
            property: "contentY"
            to: list.first * list.rowHeight
            duration: Motion.reduced ? 0 : Tokens.durationBase
            easing.type: Tokens.easingEnter
        }

        Connections {
            target: Touch

            function onUsedChanged() {
                // A finger may have left the focus out of sight.
                if (Touch.used)
                    return;
                list.first = list.firstSeen;
                list.follow();
                slide.restart();
            }
        }

        Repeater {
            // One more is seen in part while they scroll.
            model: Math.ceil(list.height / list.rowHeight) + 1

            delegate: RowFrame {
                id: row

                // Its place on the screen.
                required property int index
                readonly property int place: list.firstSeen + index
                readonly property var song: (root.music.song, root.music.shuffled, list.count, root.music.upcomingAt(place))
                readonly property bool current: place === root.music.queueFocus && !Touch.used

                visible: place < list.count
                y: place * list.rowHeight
                width: list.width
                height: list.rowHeight
                metrics: root.metrics
                focused: current && !root.music.onRemoval
                selected: current

                Tap {
                    onTapped: root.music.touch(Touching.Upcoming, row.place, 0)
                }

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
                    opacity: row.current || Touch.used ? 1 : 0
                    color: focused ? Tokens.focusFill : "transparent"
                    transform: Lift {
                        target: removal
                        focused: removal.focused
                    }

                    Tap {
                        gesturePolicy: TapHandler.ReleaseWithinBounds
                        margin: 12 * root.metrics.unit
                        onTapped: root.music.touch(Touching.Removal, row.place, 0)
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
}
