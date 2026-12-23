import QtQuick
import Hearth.Design

// What the titles of a row have in common, above them.
Text {
    required property Metrics metrics

    leftPadding: metrics.marginX
    rightPadding: metrics.marginX
    topPadding: 12 * metrics.unit
    bottomPadding: 18 * metrics.unit
    textFormat: Text.PlainText
    elide: Text.ElideRight
    color: Tokens.textPrimary
    font.family: Tokens.fontFamily
    font.weight: Tokens.fontWeight
    font.pixelSize: metrics.labelSize
    lineHeightMode: Text.FixedHeight
    lineHeight: metrics.labelLine
}
