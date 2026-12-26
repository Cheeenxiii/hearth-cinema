pragma Singleton

import QtQuick
import Hearth.Kit

// What moves under a finger, or after it, in the whole application.
QtObject {
    // How many views do.
    property int views: 0
    // A finger touched the screen since, and may be about to change the page.
    property bool pressed: false
    // Nothing else happens on the page.
    readonly property bool alone: views > 0 && !pressed

    readonly property Connections ofTouch: Connections {
        target: Touch

        function onPressed(): void {
            Sliding.pressed = true;
        }
    }
}
