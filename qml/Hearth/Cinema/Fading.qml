import QtQuick
import Hearth.Design

// Fades in and out as one picture, and leaves faster than it comes, so that the
// texts of two pages do not mix.
Item {
    id: root

    required property bool shown
    property int leaving: Tokens.durationFast

    // It is wholly there, or wholly gone.
    signal settled

    function follow() {
        fade.to = shown ? 1 : 0;
        fade.duration = shown ? Tokens.durationSlow : leaving;
        fade.easing.type = shown ? Tokens.easingMove : Tokens.easingExit;
        fade.restart();
    }

    onShownChanged: follow()
    Component.onCompleted: {
        if (shown)
            follow();
    }

    opacity: 0
    visible: opacity > 0
    layer.enabled: opacity > 0 && opacity < 1

    NumberAnimation {
        id: fade

        target: root
        property: "opacity"
        onFinished: root.settled()
    }
}
