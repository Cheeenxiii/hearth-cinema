import QtQuick
import Hearth.Design
import Hearth.Kit

// Cards in lines, from one margin to the other, and down to the edge of the
// screen.
GridView {
    id: root

    required property WindowMetrics metrics
    // How many cards there are, and the one that has the focus.
    required property int entries
    required property int place
    // How far down the view this one was when a finger chose it: not a number if
    // none did.
    property real leftAt: NaN
    // The first card that a finger left on the screen; -1 before.
    property int keptAt: -1

    readonly property alias slides: glide.slides

    // The focus is over the cards, in the header, which keeps its place.
    property bool away: false
    readonly property alias goes: move.running
    // It is where it opens, which needs its height. Before, it goes nowhere in sight.
    property bool opened: false

    // The cards are one under the other, and as high as this; 0 for cards in lines.
    property real lineHeight: 0
    // The least width of a card: three fit across a phone.
    readonly property real leastWidth: {
        if (lineHeight > 0)
            return width;
        return metrics.upright ? 180 * metrics.unit : metrics.libraryTile;
    }
    readonly property int columns: metrics.gridColumns(width, leastWidth, metrics.libraryGap)
    readonly property real cardWidth: metrics.gridTileWidth(width, leastWidth, metrics.libraryGap)

    // How high a cover is for its width.
    property real coverShape: 1.42
    readonly property real usualHeight: Math.round(coverShape * cardWidth) + metrics.space3 + 2 * metrics.captionLine + metrics.space5
    readonly property real usualFoot: metrics.space7 + metrics.space6 + SafeArea.bottom

    // How many cards a line has now.
    signal arranged(int columns)

    leftMargin: metrics.marginX
    // Else a rounding could leave the last column out.
    rightMargin: 0
    topMargin: metrics.space4
    bottomMargin: usualFoot
    cellWidth: cardWidth + metrics.libraryGap
    cellHeight: lineHeight > 0 ? lineHeight : usualHeight
    clip: true
    // It grows without the grid starting again under the finger.
    model: ListModel {
        id: cells
    }
    highlightRangeMode: away ? GridView.NoHighlightRange : GridView.ApplyRange
    preferredHighlightBegin: metrics.space4
    preferredHighlightEnd: height - bottomMargin
    highlightMoveDuration: opened ? Tokens.durationSlow : 0
    boundsBehavior: Flickable.DragOverBounds
    boundsMovement: Flickable.StopAtBounds
    contentItem.transform: Stretch {
        view: root
    }

    Glide {
        id: glide

        view: root
    }

    NumberAnimation {
        id: move

        target: root
        property: "contentY"
        duration: Tokens.durationSlow
        easing.type: Tokens.easingMove
    }

    function fill() {
        if (entries < cells.count)
            cells.remove(entries, cells.count - entries);
        else if (entries > cells.count)
            cells.append(Array.from({
                length: entries - cells.count
            }, () => ({})));
        // It refuses a place that it does not have yet.
        seat();
    }

    // Under a finger the grid stays there: what it opens takes the focus where it
    // was touched.
    function seat() {
        currentIndex = Touch.used ? place : Qt.binding(() => root.place);
    }

    // The grid goes to the focus only when it changes: this sends it there from
    // wherever it is.
    function follow() {
        if (!away)
            currentIndex = -1;
        seat();
    }

    function keep() {
        keptAt = indexAt(0, contentY + preferredHighlightBegin + cellHeight / 2);
    }

    function go(to: real) {
        if (!opened) {
            contentY = to;
            return;
        }
        move.to = to;
        move.restart();
    }

    // How far down the grid is once this card is in sight.
    function reach(index: int): real {
        const first = originY + (headerItem?.height ?? 0);
        const top = first + Math.floor(index / columns) * cellHeight;
        const near = Math.max(top + cellHeight - preferredHighlightEnd, Math.min(contentY, top - preferredHighlightBegin));
        const start = originY - topMargin;
        return Math.max(start, Math.min(near, originY + contentHeight + bottomMargin - height));
    }

    // The focus comes to a card, which may be the current one already: the grid does
    // not move for that.
    function come() {
        if (!away)
            go(reach(place));
    }

    // Has this cover so far down the view, or as near as the ends let it.
    function show(index: int, down: real) {
        // Its lines have the height that they have now.
        forceLayout();
        positionViewAtIndex(index, GridView.Beginning);
        contentY -= down;
        returnToBounds();
    }

    // It opens where it was left.
    function open() {
        if (opened || height <= 0)
            return;
        if (!away) {
            forceLayout();
            contentY = reach(place);
        }
        follow();
        keptAt = -1;
        if (leftAt > -cellHeight && leftAt < height) {
            show(place, leftAt);
            keep();
        }
        forceLayout();
        opened = true;
    }

    // A finger sends the grid back to its start.
    function rise() {
        glide.rise();
    }

    // The window has turned: what was on the screen, or has the focus, still is.
    function settle() {
        if (!Touch.used)
            follow();
        else if (keptAt >= 0)
            show(keptAt, preferredHighlightBegin);
    }

    onHeightChanged: Qt.callLater(open)
    onEntriesChanged: fill()
    onAwayChanged: {
        if (!away && !Touch.used)
            Qt.callLater(come);
    }
    onPlaceChanged: move.stop()
    onMovementStarted: move.stop()
    onSlidesChanged: {
        if (!slides)
            keep();
    }
    onColumnsChanged: arranged(columns)
    Window.onWidthChanged: Qt.callLater(settle)
    Window.onHeightChanged: Qt.callLater(settle)
    Component.onCompleted: {
        arranged(columns);
        fill();
        Qt.callLater(open);
    }

    Connections {
        target: Touch

        // A finger may have left the focus out of sight.
        function onUsedChanged() {
            if (Touch.used)
                root.seat();
            else
                root.follow();
        }
    }
}
