import QtQuick
import Hearth.Design
import Hearth.Kit

// Notes in place of a cover.
PathShape {
    anchors.centerIn: parent
    path: KitIcons.path("music-notes")
    drawingSize: Icons.viewBoxSize
    size: parent.width / 3
    color: Tokens.textTertiary
}
