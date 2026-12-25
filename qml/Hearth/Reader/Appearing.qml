import QtQuick
import Hearth.Design

// What comes over the pages, and goes away.
Item {
    required property bool shown

    opacity: shown ? 1 : 0
    visible: opacity > 0
    enabled: shown

    Behavior on opacity {
        NumberAnimation {
            duration: Tokens.durationBase
        }
    }
}
