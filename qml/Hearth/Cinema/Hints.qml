import QtQuick
import Hearth.Design

// What the buttons do now, at the bottom right.
HintBar {
    id: root

    // Empty for a button that does nothing, or needs no word.
    required property string accept
    required property string back

    anchors.right: parent.right
    anchors.rightMargin: metrics.marginX
    // The names on the buttons depend on the controller, which is not known.
    buttonLabels: Controller.Position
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
