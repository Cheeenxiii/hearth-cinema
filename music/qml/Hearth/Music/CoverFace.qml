import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The cover in large, and beside it, what the song is and what can be done.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    readonly property bool upright: metrics.upright
    // Of an upright window: under the way back, and what the cover can take there.
    readonly property real above: 146 * metrics.unit
    readonly property real room: height - above - column.height - (Touch.used ? 2 : 3) * metrics.space6

    Cover {
        id: cover

        x: root.upright ? (parent.width - width) / 2 : 170 * root.metrics.unit
        // In the middle of an upright window, with what is under it.
        y: root.upright ? root.above + (root.room - height) / 2 : 120 * root.metrics.unit
        width: root.upright ? Math.min(parent.width - 2 * root.metrics.marginX, root.room) : 700 * root.metrics.unit
        height: width
        metrics: root.metrics
        cover: root.music.song.cover ?? ""
    }

    UiText {
        id: nextLabel

        anchors.left: cover.left
        anchors.top: cover.bottom
        anchors.topMargin: root.metrics.space6
        visible: !root.upright && root.music.next !== ""
        metrics: root.metrics
        textStyle: UiText.Label
        color: Tokens.textTertiary
        text: qsTr("Up next")
    }

    UiText {
        anchors.left: nextLabel.right
        anchors.leftMargin: root.metrics.space3
        anchors.right: cover.right
        anchors.verticalCenter: nextLabel.verticalCenter
        visible: nextLabel.visible
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Label
        color: Tokens.textSecondary
        text: root.music.next
    }

    Column {
        id: column

        x: root.upright ? root.metrics.marginX : 980 * root.metrics.unit
        y: root.upright ? cover.y + cover.height + root.metrics.space6 : cover.y + (cover.height - height) / 2
        width: root.upright ? parent.width - 2 * x : 770 * root.metrics.unit

        UiText {
            width: parent.width
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: {
                const song = root.music.song;
                //: Where a song is among those that play.
                const place = qsTr("%1 of %2").arg(song.place).arg(song.count);
                //: %1 is an album, and %2 is "3 of 12".
                return song.album ? qsTr("%1 · %2").arg(song.album).arg(place) : place;
            }
        }

        UiText {
            width: parent.width
            topPadding: root.metrics.space3
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: root.upright ? UiText.Title : UiText.Display
            text: root.music.song.title ?? ""
        }

        UiText {
            width: parent.width
            topPadding: root.metrics.space3
            visible: text !== ""
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Heading
            color: Tokens.textSecondary
            text: root.music.song.artist ?? ""
        }

        Item {
            width: parent.width
            height: root.metrics.space7
        }

        ProgressBar {
            id: bar

            width: parent.width
            height: root.metrics.sliderTrack
            music: root.music

            Rectangle {
                id: knob

                readonly property bool focused: root.music.focus === Playing.Bar && !Touch.used

                x: bar.reached * bar.width - width / 2
                anchors.verticalCenter: parent.verticalCenter
                width: root.metrics.sliderKnob
                height: width
                radius: width / 2
                color: Tokens.accent
                transform: Lift {
                    target: knob
                    focused: knob.focused
                    focusScale: Tokens.knobScale
                }

                FocusRing {
                    visible: knob.focused
                    metrics: root.metrics
                    targetRadius: knob.radius
                }
            }

            MultiPointTouchArea {
                function slide(points: var, left: bool): void {
                    root.music.slide(Math.min(Math.max(0, points[0].x / width), 1), left);
                }

                anchors.centerIn: parent
                width: parent.width
                height: 88 * root.metrics.unit
                maximumTouchPoints: 1
                mouseEnabled: false
                onPressed: points => slide(points, false)
                onUpdated: points => slide(points, false)
                onReleased: points => slide(points, true)
                onCanceled: root.music.cancelSlide()
            }
        }

        Item {
            width: parent.width
            height: elapsed.height + root.metrics.space3

            Time {
                id: elapsed

                anchors.bottom: parent.bottom
                text: Clock.time(root.music.position)
            }

            Time {
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                text: root.music.length > 0 ? Clock.time(root.music.length) : ""
            }
        }

        Item {
            width: parent.width
            height: root.metrics.space5
        }

        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            // From one side to the other in an upright window.
            spacing: root.upright ? Math.min((parent.width - 480 * root.metrics.unit) / 4, root.metrics.space7) : root.metrics.space4

            Button {
                icon: KitIcons.path("shuffle")
                focused: root.music.focus === Playing.Shuffle
                onChosen: root.music.touch(Touching.Control, Playing.Shuffle, 0)
                on: root.music.shuffled
            }

            Button {
                icon: KitIcons.path("skip-back-fill")
                focused: root.music.focus === Playing.ToPrevious
                onChosen: root.music.touch(Touching.Control, Playing.ToPrevious, 0)
            }

            Button {
                icon: root.music.playing ? KitIcons.path("pause") : Icons.path("play")
                focused: root.music.focus === Playing.Play
                onChosen: root.music.touch(Touching.Control, Playing.Play, 0)
                main: true
            }

            Button {
                icon: KitIcons.path("skip-forward")
                focused: root.music.focus === Playing.ToNext
                onChosen: root.music.touch(Touching.Control, Playing.ToNext, 0)
                held: !root.music.canSkip
            }

            Button {
                icon: KitIcons.path(root.music.repeating === Playing.RepeatOne ? "repeat-once" : "repeat")
                focused: root.music.focus === Playing.Repeat
                onChosen: root.music.touch(Touching.Control, Playing.Repeat, 0)
                on: root.music.repeating !== Playing.RepeatOff
            }
        }

        Item {
            width: parent.width
            height: root.metrics.space6
        }

        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: root.metrics.space4

            WayPill {
                visible: root.music.words.length > 0
                metrics: root.metrics
                icon: KitIcons.path("microphone-stage")
                focused: root.music.focus === Playing.ToWords
                onChosen: root.music.touch(Touching.Control, Playing.ToWords, 0)
                text: qsTr("Lyrics")
            }

            WayPill {
                metrics: root.metrics
                icon: KitIcons.path("queue")
                focused: root.music.focus === Playing.ToQueue
                onChosen: root.music.touch(Touching.Control, Playing.ToQueue, 0)
                text: qsTr("Queue")
            }
        }
    }

    component Button: RoundButton {
        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
    }

    component Time: UiText {
        metrics: root.metrics
        textStyle: UiText.Label
        color: Tokens.textSecondary
        font.features: ({
                "tnum": 1
            })
    }
}
