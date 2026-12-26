pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The words of the song, which follow the voice when it is known when each line
// is sung.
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
        x: list.x
        anchors.verticalCenter: list.verticalCenter
        visible: root.music.words.length === 0 && !root.music.awaitingWords
        metrics: root.metrics
        textStyle: UiText.Title
        color: Tokens.textTertiary
        text: qsTr("This song has no lyrics.")
    }

    ListView {
        id: list

        // A finger moves it, or threw it.
        readonly property bool slides: moving || glide.running

        // Where the line that is sung is at its place.
        function wanted(): real {
            const last = originY + contentHeight - height;
            return Math.max(originY, Math.min(currentItem.y - preferredHighlightBegin, last));
        }

        // A finger may look at the other lines for a while.
        function follow(): void {
            if (!Touch.used || !root.music.timed || currentItem === null || slides || look.running)
                return;
            slide.to = wanted();
            slide.restart();
        }

        // The list opens where the song is, and does not go there.
        function open(): void {
            if (!Touch.used || !root.music.timed || currentItem === null)
                return;
            slide.stop();
            positionViewAtIndex(currentIndex, ListView.Beginning);
            contentY = wanted();
        }

        // The words start on the margin of an upright window.
        x: root.metrics.upright ? root.metrics.marginX - root.metrics.space3 : 680 * root.metrics.unit
        y: (root.metrics.upright ? 150 : 100) * root.metrics.unit
        width: root.metrics.upright ? parent.width - 2 * x : 1120 * root.metrics.unit
        height: root.metrics.upright ? bar.y - y - root.metrics.space5 : 840 * root.metrics.unit
        interactive: Touch.used
        boundsBehavior: Flickable.DragOverBounds
        // Without a finger, the first line is under where the bounds would leave it.
        boundsMovement: Touch.used ? Flickable.StopAtBounds : Flickable.FollowBoundsBehavior
        contentItem.transform: Stretch {
            view: list
        }
        model: root.music.words
        currentIndex: Math.max(0, root.music.line)
        // The line that is sung or read, with some of those before it.
        preferredHighlightBegin: 0.3 * height
        preferredHighlightEnd: preferredHighlightBegin
        // The view would leap to the highlight from where a finger left it.
        highlightRangeMode: Touch.used ? ListView.NoHighlightRange : ListView.StrictlyEnforceRange
        highlightFollowsCurrentItem: !Touch.used
        highlightMoveDuration: Motion.reduced ? 0 : 2 * Tokens.durationSlow
        highlightMoveVelocity: -1
        onCurrentIndexChanged: follow()
        Component.onCompleted: open()
        onModelChanged: open()
        onHeightChanged: open()
        onSlidesChanged: {
            if (slides) {
                slide.stop();
                look.stop();
            } else {
                look.restart();
            }
        }

        Timer {
            id: look

            interval: 4000
            onTriggered: list.follow()
        }

        NumberAnimation {
            id: slide

            target: list
            property: "contentY"
            duration: list.highlightMoveDuration
            easing.type: Tokens.easingMove
        }

        Glide {
            id: glide

            view: list
        }

        delegate: Item {
            id: line

            required property int index
            required property string modelData
            readonly property bool sung: index === root.music.sung
            readonly property bool looked: root.music.onLine && index === root.music.line

            width: list.width
            height: modelData === "" ? root.metrics.titleLine : text.height + root.metrics.space6

            Tap {
                onTapped: {
                    look.stop();
                    root.music.touch(Touching.Line, line.index, 0);
                }
            }

            // Nobody sings for a while.
            PathShape {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.music.timed && line.modelData === "" && line.sung
                path: KitIcons.path("music-notes")
                drawingSize: Icons.viewBoxSize
                size: root.metrics.iconSize
                color: Tokens.textPrimary
            }

            Rectangle {
                anchors.fill: text
                anchors.margins: -root.metrics.space3
                visible: line.looked
                radius: root.metrics.radiusMedium
                color: Tokens.stroke
                border.color: Tokens.focusRing
                border.width: root.metrics.focusFrameWidth
            }

            UiText {
                id: text

                anchors.verticalCenter: parent.verticalCenter
                x: root.metrics.space3
                width: parent.width - 2 * x
                wrapMode: Text.Wrap
                metrics: root.metrics
                textStyle: UiText.Title
                text: line.modelData
                opacity: line.sung || line.looked || !root.music.timed ? 1 : 0.45

                Behavior on opacity {
                    NumberAnimation {
                        duration: Tokens.durationSlow
                    }
                }
            }
        }

        layer.enabled: true
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: fade
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
        }
    }

    ProgressBar {
        id: bar

        x: root.metrics.marginX
        y: parent.height - (Touch.used ? 80 : 150) * root.metrics.unit
        width: parent.width - 2 * x
        height: root.metrics.sliderTrack
        visible: root.metrics.upright
        music: root.music
    }

    Rectangle {
        id: fade

        anchors.fill: list
        visible: false
        layer.enabled: true
        gradient: Gradient {
            GradientStop {
                position: 0
                color: "transparent"
            }
            GradientStop {
                position: 0.12
                color: "black"
            }
            GradientStop {
                position: 0.7
                color: "black"
            }
            GradientStop {
                position: 1
                color: "transparent"
            }
        }
    }
}
