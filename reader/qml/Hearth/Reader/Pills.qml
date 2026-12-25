import QtQuick
import Hearth.Kit

// Buttons side by side in the middle of a column. In an upright window, they take
// the lines that they need.
Flow {
    required property WindowMetrics metrics

    // What they take on one line. What repeats them has no width.
    readonly property real line: Array.from(children).filter(child => child.width > 0).reduce((all, button) => all + button.width + spacing, -spacing)

    anchors.horizontalCenter: parent.horizontalCenter
    width: Math.max(0, Math.min(parent.width, line))
    spacing: metrics.space3
}
