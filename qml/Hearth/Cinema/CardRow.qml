import QtQuick
import Hearth.Design

// Cards side by side, which slide under the focus.
ListView {
    id: root

    required property Metrics metrics
    required property real cardWidth
    required property int count
    // The one that has the focus.
    required property int column

    orientation: ListView.Horizontal
    interactive: false
    spacing: metrics.homeTileGap
    leftMargin: metrics.marginX
    rightMargin: metrics.marginX
    model: count
    currentIndex: column
    // A new model sends the list back to its start.
    onModelChanged: currentIndex = Qt.binding(() => column)
    // The card before the one that has the focus stays in sight.
    highlightRangeMode: ListView.ApplyRange
    preferredHighlightBegin: metrics.marginX + cardWidth + spacing
    preferredHighlightEnd: width - metrics.marginX
    highlightMoveDuration: Tokens.durationSlow
    highlightMoveVelocity: -1
}
