pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// What was downloaded, a line for each: its picture, its name, what there is to
// know of it, and what can be done with its copy.
FocusList {
    id: root

    required property WindowMetrics metrics
    // Changes when what `describe` tells does.
    required property int edition
    // The line at a place: its `name`, what is told `about` it, the address of its
    // `picture`, the `icon` of its action, empty for none, and how far its copy
    // is, from 0 to 1, or -1.
    required property var describe
    // The focus is in the list, on the action of its line or on the line itself.
    required property bool focused
    required property bool onAction

    // The pictures are those of covers, which stand, or else of scenes.
    required property bool covers

    signal lineChosen(int place)
    signal actionChosen(int place)

    delegate: Item {
        id: line

        required property int index
        readonly property var told: root.edition >= 0 ? root.describe(index) : ({})
        readonly property bool aimed: root.focused && root.place === index && !Touch.used

        width: ListView.view.width
        height: card.height + root.metrics.space5

        Tap {
            onTapped: root.lineChosen(line.index)
        }

        Card {
            id: card

            x: root.metrics.lineX
            anchors.verticalCenter: parent.verticalCenter
            width: {
                if (root.covers)
                    return (root.metrics.upright ? 176 : 180) * root.metrics.unit;
                return (root.metrics.upright ? 256 : 320) * root.metrics.unit;
            }
            height: root.covers ? width * 3 / 2 : width * 9 / 16
            address: line.told.picture ?? ""
            focused: line.aimed && !root.onAction
            metrics: root.metrics
        }

        Column {
            anchors.left: card.right
            anchors.leftMargin: root.metrics.space4
            anchors.right: action.visible ? action.left : parent.right
            anchors.rightMargin: action.visible ? root.metrics.space4 : root.metrics.lineX
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6 * root.metrics.unit

            UiText {
                width: parent.width
                text: line.told.name ?? ""
                elide: Text.ElideRight
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                metrics: root.metrics
                textStyle: UiText.Body
            }

            UiText {
                width: parent.width
                visible: text !== ""
                text: line.told.about ?? ""
                color: Tokens.textSecondary
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
                metrics: root.metrics
                textStyle: UiText.Caption
            }
        }

        Rectangle {
            id: action

            readonly property bool lit: line.aimed && root.onAction
            readonly property real progress: line.told.progress ?? -1

            anchors.right: parent.right
            anchors.rightMargin: root.metrics.lineX
            anchors.verticalCenter: parent.verticalCenter
            visible: (line.told.icon ?? "") !== ""
            width: 72 * root.metrics.unit
            height: width
            radius: width / 2
            color: lit ? Tokens.focusFill : Tokens.bgElevated
            transform: Lift {
                target: action
                focused: action.lit
            }

            Icon {
                anchors.centerIn: parent
                name: line.told.icon ?? ""
                size: 34 * root.metrics.unit
                color: action.lit ? Tokens.textOnFocus : Tokens.textPrimary
            }

            ProgressRing {
                anchors.fill: parent
                visible: action.progress >= 0
                metrics: root.metrics
                progress: Math.max(0, action.progress)
                lit: action.lit
            }

            Tap {
                margin: root.metrics.touchReach(action.height)
                gesturePolicy: TapHandler.WithinBounds
                onTapped: root.actionChosen(line.index)
            }
        }
    }
}
