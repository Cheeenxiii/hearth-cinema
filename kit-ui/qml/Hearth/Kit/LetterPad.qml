pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The letters that a search is typed with.
Item {
    id: root

    required property Metrics metrics
    required property bool focused
    // The one that has the focus, or gets it back.
    required property int key

    readonly property real gap: 4 * metrics.unit
    readonly property real cellWidth: (width + gap) / LetterKeys.columns
    readonly property real cellHeight: 78 * metrics.unit

    signal tapped(key: int)

    height: childrenRect.height

    Repeater {
        model: LetterKeys.count

        Rectangle {
            id: cell

            required property int index

            readonly property var place: LetterKeys.at(index)
            readonly property bool focused: root.focused && index === root.key
            readonly property color ink: focused ? Tokens.textOnFocus : Tokens.textPrimary

            x: place.column * root.cellWidth
            y: place.line * root.cellHeight
            width: place.span * root.cellWidth - root.gap
            height: root.cellHeight - root.gap
            radius: root.metrics.radiusMedium
            color: focused ? Tokens.focusFill : Tokens.bgElevated
            transform: Lift {
                target: cell
                focused: cell.focused
            }

            Tap {
                onTapped: root.tapped(cell.index)
            }

            UiText {
                anchors.centerIn: parent
                //: The key that puts a space between two words.
                text: cell.place.letter ?? (cell.place.erases ? "" : qsTr("Space"))
                color: cell.ink
                metrics: root.metrics
            }

            Icon {
                anchors.centerIn: parent
                visible: cell.place.erases ?? false
                name: "backspace"
                size: root.metrics.iconRow
                color: cell.ink
            }
        }
    }
}
