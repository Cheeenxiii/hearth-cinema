import QtQuick
import Hearth.Design
import Hearth.Kit

// What the buttons do now, at the bottom right.
HintBar {
    id: root

    // Empty for a button that does nothing, or needs no word.
    required property string accept
    required property string back

    // There is something to tell.
    property bool wanted: true
    // What the menu takes at the bottom.
    property real footHeight: 0

    visible: wanted && !Touch.used

    anchors.bottomMargin: metrics.marginBottom + footHeight
    anchors.right: parent.right
    anchors.rightMargin: metrics.marginX
    hints: [
        {
            button: HintBar.Back,
            label: root.back
        },
        {
            button: HintBar.Accept,
            label: root.accept
        }
    ].filter(hint => hint.label !== "")
}
