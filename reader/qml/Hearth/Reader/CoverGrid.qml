import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// Covers in lines, from one margin to the other, and down to the edge of the
// screen.
GridView {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    // The one that has the focus.
    required property int place

    // A finger moves it, or threw it.
    readonly property bool slides: moving || glide.running

    // The least width of a cover: three fit across a phone.
    readonly property real leastWidth: metrics.upright ? 180 * metrics.unit : metrics.libraryTile
    readonly property int columns: metrics.gridColumns(width, leastWidth, metrics.libraryGap)
    readonly property real cardWidth: metrics.gridTileWidth(width, leastWidth, metrics.libraryGap)

    leftMargin: metrics.marginX
    // Else a rounding could leave the last column out.
    rightMargin: 0
    topMargin: metrics.space4
    bottomMargin: metrics.space7 + metrics.space6 + SafeArea.bottom
    cellWidth: cardWidth + metrics.libraryGap
    cellHeight: Math.round(1.42 * cardWidth) + metrics.space3 + 2 * metrics.captionLine + metrics.space5
    clip: true
    currentIndex: place
    // A new model sends the grid back to its start.
    onModelChanged: currentIndex = Qt.binding(() => root.place)
    highlightRangeMode: GridView.ApplyRange
    preferredHighlightBegin: metrics.space4
    preferredHighlightEnd: height - bottomMargin
    highlightMoveDuration: Tokens.durationSlow
    boundsBehavior: Flickable.DragOverBounds
    boundsMovement: Flickable.StopAtBounds
    contentItem.transform: Stretch {
        view: root
    }

    Glide {
        id: glide

        view: root
    }

    onColumnsChanged: reader.setColumns(columns)
    Component.onCompleted: reader.setColumns(columns)
}
