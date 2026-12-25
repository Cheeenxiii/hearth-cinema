import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Covers in lines, from one margin to the other.
GridView {
    id: root

    required property Music music
    required property Metrics metrics
    required property int entries
    // The card that has the focus.
    required property int place

    readonly property int columns: metrics.libraryColumns(width)
    readonly property real cardWidth: metrics.libraryTileWidth(width)
    leftMargin: metrics.marginX
    // Else a rounding could leave the last column out.
    rightMargin: 0
    topMargin: metrics.space4
    cellWidth: cardWidth + metrics.libraryGap
    cellHeight: cardWidth + metrics.space3 + 2 * metrics.captionLine + metrics.space5
    clip: true
    interactive: false
    model: entries
    currentIndex: place
    // A new model sends the grid back to its start.
    onModelChanged: currentIndex = Qt.binding(() => root.place)
    highlightRangeMode: GridView.ApplyRange
    preferredHighlightBegin: metrics.space4
    preferredHighlightEnd: height
    highlightMoveDuration: Tokens.durationSlow
    boundsBehavior: Flickable.StopAtBounds

    onColumnsChanged: music.setColumns(columns)
    Component.onCompleted: {
        music.setColumns(columns);
        // It opens on the card that has the focus, even in the last line.
        positionViewAtIndex(place, GridView.Contain);
    }
}
