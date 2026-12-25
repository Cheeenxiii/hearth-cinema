pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import Hearth.Design
import Hearth.Music

// The words of the song, which follow the voice when it is known when each line
// is sung.
Item {
    id: root

    required property Music music
    required property Metrics metrics

    SongAside {
        music: root.music
        metrics: root.metrics
    }

    UiText {
        x: list.x
        anchors.verticalCenter: list.verticalCenter
        visible: root.music.words.length === 0
        metrics: root.metrics
        textStyle: UiText.Title
        color: Tokens.textTertiary
        text: qsTr("This song has no lyrics.")
    }

    ListView {
        id: list

        x: 680 * root.metrics.unit
        y: 100 * root.metrics.unit
        width: 1120 * root.metrics.unit
        height: 840 * root.metrics.unit
        interactive: false
        model: root.music.words
        currentIndex: Math.max(0, root.music.line)
        // The line that is sung, with some of those before it.
        preferredHighlightBegin: height * (root.music.timed ? 0.3 : 0)
        preferredHighlightEnd: preferredHighlightBegin
        highlightRangeMode: root.music.timed ? ListView.StrictlyEnforceRange : ListView.ApplyRange
        highlightMoveDuration: Motion.reduced ? 0 : 2 * Tokens.durationSlow
        highlightMoveVelocity: -1

        delegate: Item {
            id: line

            required property int index
            required property string modelData
            readonly property bool sung: index === root.music.sung
            readonly property bool looked: root.music.onLine && index === root.music.line

            width: list.width
            height: modelData === "" ? root.metrics.titleLine : text.height + root.metrics.space6

            // Nobody sings for a while.
            PathShape {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.music.timed && line.modelData === "" && line.sung
                path: MusicIcons.path("music-notes")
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

    Rectangle {
        id: fade

        anchors.fill: list
        visible: false
        layer.enabled: true
        gradient: Gradient {
            GradientStop {
                position: 0
                color: root.music.timed || !list.atYBeginning ? "transparent" : "black"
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
