import QtQuick
import Hearth.Kit

// The way back of a finger, at the top left, where no menu is.
MenuEntry {
    // There is something to go back from.
    required property bool wanted

    x: metrics.marginX
    y: 34 * metrics.unit
    width: height
    reach: 20 * metrics.unit
    visible: wanted && Touch.used
    focused: false
    icon: "caret-left"
}
