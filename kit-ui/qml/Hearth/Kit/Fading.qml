import QtQuick
import Hearth.Design

// Fades in and out as one picture, and leaves faster than it comes, so that the
// texts of two pages do not mix. With a `travel`, it slides in and out instead, and
// hides what is under it all the way.
Item {
    id: root

    required property bool shown
    property int coming: Tokens.durationSlow
    property int leaving: Tokens.durationFast
    // From how far on the right it slides in, and out; 0 to fade.
    property real travel: 0
    property real away: 0
    // What leaves uncovers it: it has nowhere to come from.
    property bool uncovered: false
    // Nothing under it can be seen, if it is opaque.
    readonly property bool whole: opacity === 1 && away === 0

    // It is wholly there, or wholly gone.
    signal settled

    function follow() {
        if (shown && uncovered) {
            opacity = 1;
            return;
        }
        if (travel > 0) {
            fade.stop();
            if (shown && opacity === 0)
                away = travel;
            opacity = 1;
            slide.to = shown ? 0 : travel;
            slide.duration = shown ? coming : leaving;
            slide.restart();
            return;
        }
        slide.stop();
        away = 0;
        fade.to = shown ? 1 : 0;
        fade.duration = shown ? coming : leaving;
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

    transform: Translate {
        x: root.away
    }

    readonly property bool moves: fade.running || slide.running

    onMovesChanged: {
        if (!moves)
            settled();
    }

    NumberAnimation {
        id: slide

        target: root
        property: "away"
        easing.type: Tokens.easingEnter
        onFinished: {
            if (!root.shown)
                root.opacity = 0;
        }
    }

    NumberAnimation {
        id: fade

        target: root
        property: "opacity"
    }
}
