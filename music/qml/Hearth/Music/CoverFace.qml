import QtQuick
import Hearth.Design
import Hearth.Music

// The cover in large, and beside it, what the song is and what can be done.
Item {
    id: root

    required property Music music
    required property Metrics metrics

    Cover {
        id: cover

        x: 170 * root.metrics.unit
        y: 120 * root.metrics.unit
        width: 700 * root.metrics.unit
        height: width
        metrics: root.metrics
        cover: root.music.song.cover ?? ""
    }

    UiText {
        id: nextLabel

        anchors.left: cover.left
        anchors.top: cover.bottom
        anchors.topMargin: root.metrics.space6
        visible: root.music.next !== ""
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

        anchors.verticalCenter: cover.verticalCenter
        x: 980 * root.metrics.unit
        width: 770 * root.metrics.unit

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
            textStyle: UiText.Display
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

                readonly property bool focused: root.music.focus === Playing.Bar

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
            spacing: root.metrics.space4

            Button {
                icon: MusicIcons.path("shuffle")
                focused: root.music.focus === Playing.Shuffle
                on: root.music.shuffled
            }

            Button {
                icon: MusicIcons.path("skip-back")
                focused: root.music.focus === Playing.ToPrevious
            }

            Button {
                icon: root.music.playing ? MusicIcons.path("pause") : Icons.path("play")
                focused: root.music.focus === Playing.Play
                main: true
            }

            Button {
                icon: MusicIcons.path("skip-forward")
                focused: root.music.focus === Playing.ToNext
                held: root.music.upcoming === 0 && root.music.repeating !== Playing.RepeatAll
            }

            Button {
                icon: MusicIcons.path(root.music.repeating === Playing.RepeatOne ? "repeat-once" : "repeat")
                focused: root.music.focus === Playing.Repeat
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
                icon: MusicIcons.path("microphone-stage")
                focused: root.music.focus === Playing.ToWords
                text: qsTr("Lyrics")
            }

            WayPill {
                metrics: root.metrics
                icon: MusicIcons.path("queue")
                focused: root.music.focus === Playing.ToQueue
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
