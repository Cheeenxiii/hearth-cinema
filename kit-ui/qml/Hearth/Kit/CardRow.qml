import QtQuick
import Hearth.Design
import Hearth.Kit

// Cards side by side.
FocusList {
    required property Metrics metrics
    required property real cardWidth

    orientation: ListView.Horizontal
    spacing: metrics.homeTileGap
    leftMargin: metrics.marginX
    rightMargin: metrics.marginX
    // The card before the one that has the focus stays in sight.
    preferredHighlightBegin: metrics.marginX + cardWidth + spacing
    preferredHighlightEnd: width - metrics.marginX
}
