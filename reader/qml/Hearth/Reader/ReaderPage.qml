import QtQuick
import Hearth.Design
import Hearth.Kit

// A page, there as long as it is seen. It fades in, and out faster, as a still
// picture: what it was bound to is already about the next one. Its content stays
// off the bars of the system.
Item {
    id: root

    required property bool shown
    property alias sourceComponent: content.sourceComponent

    opacity: shown ? 1 : 0
    visible: opacity > 0
    layer.enabled: opacity < 1 || !shown
    layer.live: shown

    Behavior on opacity {
        NumberAnimation {
            duration: root.shown ? Tokens.durationSlow : Tokens.durationFast
            easing.type: root.shown ? Tokens.easingMove : Tokens.easingExit
        }
    }

    Loader {
        id: content

        anchors.fill: parent
        anchors.leftMargin: SafeArea.left
        anchors.topMargin: SafeArea.top
        anchors.rightMargin: SafeArea.right
        anchors.bottomMargin: SafeArea.bottom
        active: root.visible || root.shown
    }
}
