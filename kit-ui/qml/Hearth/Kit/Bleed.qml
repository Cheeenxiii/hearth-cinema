import QtQuick
import Hearth.Kit

// Fills the page and what the system has around it, up to the edges of the
// screen.
Item {
    anchors.fill: parent
    anchors.leftMargin: -SafeArea.left
    anchors.topMargin: -SafeArea.top
    anchors.rightMargin: -SafeArea.right
    anchors.bottomMargin: -SafeArea.bottom
}
