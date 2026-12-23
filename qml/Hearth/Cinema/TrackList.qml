import QtQuick
import Hearth.Design
import Hearth.Cinema

// The voices or the subtitles that the viewer can choose, a few at a time.
ListView {
    id: root

    required property Player player
    required property Metrics metrics

    readonly property int mostShown: 5
    readonly property real rowHeight: 76 * metrics.unit

    width: 640 * metrics.unit
    height: Math.min(count, mostShown) * rowHeight
    clip: true
    interactive: false
    model: player.listCount
    currentIndex: player.listRow
    // A longer list starts over from its first line.
    onModelChanged: currentIndex = Qt.binding(() => root.player.listRow)
    highlightRangeMode: ListView.ApplyRange
    preferredHighlightBegin: rowHeight
    preferredHighlightEnd: height - rowHeight
    highlightMoveDuration: Tokens.durationBase
    highlightMoveVelocity: -1

    delegate: TrackRow {
        required property int index

        // Read again each time a list opens, and when it shows all its lines.
        readonly property bool isFirst: y <= root.contentY + 1
        readonly property bool isLast: y + height >= root.contentY + root.height - 1

        width: root.width
        height: root.rowHeight
        track: root.player.list !== Cinema.NoControl ? root.player.listRowAt(index) : ({})
        subtitles: root.player.list === Cinema.Subtitles
        focused: ListView.isCurrentItem
        metrics: root.metrics
        // More lines follow this one.
        opacity: !focused && (isFirst && index > 0 || isLast && index < root.count - 1) ? 0.4 : 1
    }
}
