import QtQuick
import Hearth.Design

// What the titles of a row have in common, above them.
UiText {
    leftPadding: metrics.marginX
    rightPadding: metrics.marginX
    topPadding: 12 * metrics.unit
    bottomPadding: 18 * metrics.unit
    elide: Text.ElideRight
    textStyle: UiText.Label
}
