pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// What can be done with what an upright page is about: the main button, from one
// side to the other, and the others side by side under it.
Column {
    id: root

    required property WindowMetrics metrics
    // The main one first, each with its `icon`, as path data, and its `label`.
    required property list<var> actions
    // Of the one that has the focus, or -1.
    required property int focusIndex

    signal chosen(int index)

    spacing: metrics.space5

    ActionPill {
        visible: root.actions.length > 0
        width: parent.width
        centered: true
        primary: true
        current: true
        metrics: root.metrics
        icon: root.actions[0]?.icon ?? ""
        label: root.actions[0]?.label ?? ""
        focused: root.focusIndex === 0
        onTapped: root.chosen(0)
    }

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        visible: root.actions.length > 1

        Repeater {
            model: Math.max(0, root.actions.length - 1)

            ActionDisc {
                id: disc

                required property int index

                readonly property var action: root.actions[index + 1]

                metrics: root.metrics
                icon: action?.icon ?? ""
                label: action?.label ?? ""
                focused: root.focusIndex === index + 1
                onChosen: root.chosen(index + 1)
            }
        }
    }
}
