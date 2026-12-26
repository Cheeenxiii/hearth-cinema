import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The voices or the subtitles that the viewer can choose, a few at a time.
FocusList {
    id: root

    required property Player player
    required property WindowMetrics metrics
    // The height it can take.
    required property real room

    readonly property int mostShown: Math.min(5, Math.floor(room / rowHeight))
    readonly property real rowHeight: Math.max(76 * metrics.unit, metrics.leastTouch)

    width: 640 * metrics.unit
    height: Math.min(count, mostShown) * rowHeight
    clip: true
    entries: player.listCount
    place: player.listRow
    preferredHighlightBegin: rowHeight
    preferredHighlightEnd: height - rowHeight
    highlightMoveDuration: Tokens.durationBase

    onMovementStarted: player.touchList()
    onMovementEnded: player.touchList()

    delegate: TrackRow {
        required property int index

        readonly property bool isFirst: y <= root.contentY + 1
        readonly property bool isLast: y + height >= root.contentY + root.height - 1

        width: root.width
        height: root.rowHeight
        track: root.player.list !== Cinema.NoControl ? root.player.listRowAt(index) : ({})
        subtitles: root.player.list === Cinema.Subtitles
        focused: ListView.isCurrentItem && !Touch.used
        onTapped: root.player.touchPlace(index)
        metrics: root.metrics
        // The list goes on past this line.
        opacity: !focused && (isFirst && index > 0 || isLast && index < root.count - 1) ? 0.4 : 1
    }
}
