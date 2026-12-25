import QtQuick
import Hearth.Design
import Hearth.Kit

// A picture with round corners, and a ring around it while it has the focus.
CardPicture {
    id: root

    required property bool focused

    readonly property bool lit: focused && !Touch.used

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
        targetRadius: root.metrics.radiusMedium
    }
}
