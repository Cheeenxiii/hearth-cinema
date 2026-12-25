import QtQuick
import Hearth.Kit

// The way back of a finger, at the top left, where no menu is.
MenuEntry {
    // There is something to go back from.
    required property bool wanted

    // On the margin, the disc or the arrow alone.
    x: metrics.marginX - (disc ? 0 : (width - metrics.iconRow) / 2)
    y: 34 * metrics.unit
    reach: 14 * metrics.unit
    disc: !overPicture
    visible: wanted && Touch.used
    focused: false
    icon: "caret-left"
}
