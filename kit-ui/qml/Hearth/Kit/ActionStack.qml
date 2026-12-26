pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// What can be done with what a page is about: the main button, then the others
// beside it. In an upright window, it goes from one side to the other, over them.
Item {
    id: root

    required property WindowMetrics metrics
    // The main one first, each with its `icon`, as path data, its `label`, and for the
    // others, the `progress` of what they started, from 0 to 1, if any.
    required property list<var> actions
    // Of the one that has the focus, or -1.
    required property int focusIndex

    signal chosen(int index)

    implicitHeight: others.visible ? others.y + others.height : main.height

    ActionPill {
        id: main

        y: root.metrics.upright || !others.visible ? 0 : (others.discSize - height) / 2
        visible: root.actions.length > 0
        width: root.metrics.upright ? parent.width : Math.min(implicitWidth, parent.width - (others.visible ? others.width + root.metrics.space3 : 0))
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
        id: others

        readonly property real discSize: 96 * root.metrics.unit
        // None is left out: they share what room there is, which in an upright
        // window takes half of the margins.
        readonly property real slotWidth: {
            const room = root.metrics.upright ? root.width + root.metrics.marginX : root.width - main.implicitWidth - root.metrics.space3;
            return Math.max(discSize, Math.min(200 * root.metrics.unit, room / Math.max(1, root.actions.length - 1)));
        }

        x: root.metrics.upright ? (parent.width - width) / 2 : main.width + root.metrics.space3
        y: root.metrics.upright ? main.height + root.metrics.space5 : 0
        visible: root.actions.length > 1

        Repeater {
            model: Math.max(0, root.actions.length - 1)

            ActionDisc {
                id: disc

                required property int index

                readonly property var action: root.actions[index + 1]

                metrics: root.metrics
                size: others.discSize
                width: others.slotWidth
                icon: action?.icon ?? ""
                label: action?.label ?? ""
                progress: action?.progress ?? -1
                focused: root.focusIndex === index + 1
                onChosen: root.chosen(index + 1)
            }
        }
    }
}
