import QtQuick
import Hearth.Design

// Fades in and out as one picture, and leaves faster than it comes, so that the
// texts of two pages do not mix.
Item {
    id: root

    required property bool shown
    property int leaving: Tokens.durationFast
    // Something comes over it, and it does not fade.
    property bool covered: false

    signal faded

    function follow() {
        fade.to = shown ? 1 : covered ? opacity : 0;
        fade.duration = shown ? Tokens.durationSlow : leaving;
        fade.easing.type = shown ? Tokens.easingMove : Tokens.easingExit;
        fade.restart();
    }

    onShownChanged: follow()
    Component.onCompleted: follow()

    opacity: 0
    visible: opacity > 0
    layer.enabled: opacity > 0 && opacity < 1

    NumberAnimation {
        id: fade

        target: root
        property: "opacity"
        onFinished: {
            if (!root.shown)
                root.faded();
        }
    }
}
