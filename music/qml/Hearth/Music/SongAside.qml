import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The song that plays, on the left of its words or of the queue.
Column {
    id: root

    required property Music music
    required property WindowMetrics metrics

    x: 120 * metrics.unit
    y: 190 * metrics.unit
    width: 440 * metrics.unit

    Cover {
        width: parent.width
        height: width
        metrics: root.metrics
        cover: root.music.song.cover ?? ""
    }

    UiText {
        width: parent.width
        topPadding: root.metrics.space5
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Heading
        text: root.music.song.title ?? ""
    }

    UiText {
        width: parent.width
        elide: Text.ElideRight
        metrics: root.metrics
        color: Tokens.textSecondary
        text: root.music.song.artist ?? ""
    }

    Item {
        width: parent.width
        height: root.metrics.space5
    }

    ProgressBar {
        width: parent.width
        height: root.metrics.sliderTrack
        music: root.music
    }

    Item {
        width: parent.width
        height: root.metrics.space5
    }

    ToggleButton {
        anchors.horizontalCenter: parent.horizontalCenter
        music: root.music
        metrics: root.metrics
    }
}
