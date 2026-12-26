import QtQuick
import Hearth.Design
import Hearth.Kit

// A picture with round corners, and a ring around it while it has the focus.
CardPicture {
    id: root

    required property bool focused
    // A finger is on it.
    property bool pressed: false

    readonly property bool lit: focused && !Touch.used

    opacity: pressed ? 0.7 : 1
    transform: Lift {
        target: root
        focused: root.lit
        focusScale: Tokens.tileFocusScale
    }

    // Outside of what the corners cut.
    FocusRing {
        parent: root
        visible: root.lit
        metrics: root.metrics
        targetRadius: root.radius
    }
}
