pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// Asks before something that may not have been meant, or says what could
// not be done.
DialogLayer {
    id: root

    required property string title
    // Empty when the title says it all.
    required property string details
    // Of its buttons, the one that changes nothing first.
    required property list<string> answers
    required property int focusIndex
    // What else there is to read before the answers.
    property Component more: null
    // Shows the answers as a menu, one under the other.
    property bool stacked: false

    signal tapped(int answer)

    // Its scrim is over the bars of the system too.
    anchors.leftMargin: -SafeArea.left
    anchors.topMargin: -SafeArea.top
    anchors.rightMargin: -SafeArea.right
    anchors.bottomMargin: -SafeArea.bottom
    active: shown && !Touch.used
    cardWidth: Math.min(metrics.dialogWidth, width - 2 * metrics.marginX)
    hints: {
        if (Touch.used)
            return [];
        const back = {
            button: HintBar.Back,
            label: answers[0]
        };
        // A on the first button does the same as B.
        return focusIndex === 0 ? [back] : [back,
            {
                button: HintBar.Accept,
                label: stacked ? qsTr("Choose") : answers[focusIndex] ?? ""
            }
        ];
    }

    // A finger reaches nothing under the dialog.
    Item {
        parent: root
        anchors.fill: parent
        z: -1

        Tap {
            gesturePolicy: TapHandler.ReleaseWithinBounds
        }
    }

    UiText {
        width: parent.width
        wrapMode: Text.Wrap
        metrics: root.metrics
        textStyle: UiText.Title
        text: root.title
    }

    UiText {
        width: parent.width
        visible: text !== ""
        wrapMode: Text.Wrap
        metrics: root.metrics
        color: Tokens.textSecondary
        text: root.details
    }

    Loader {
        width: parent.width
        visible: active
        active: root.more !== null
        sourceComponent: root.more
    }

    Grid {
        id: grid

        width: parent.width
        columns: root.stacked ? 1 : root.answers.length
        spacing: root.metrics.space3

        Repeater {
            model: root.answers

            delegate: PillButton {
                required property int index
                required property string modelData

                width: (grid.width - (grid.columns - 1) * grid.spacing) / grid.columns
                metrics: root.metrics
                focused: root.active && index === root.focusIndex
                text: modelData

                Tap {
                    // As far as the next one.
                    margin: grid.spacing / 2
                    gesturePolicy: TapHandler.ReleaseWithinBounds
                    onTapped: root.tapped(parent.index)
                }
            }
        }
    }
}
