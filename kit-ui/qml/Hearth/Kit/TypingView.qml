import QtQuick
import Hearth.Design
import Hearth.Kit

// Asks for a line of text: the field, and the keyboard under it.
Item {
    id: root

    required property Metrics metrics
    required property TextEntryView entry
    required property int buttonLabels
    required property string title
    // Under the field: what went wrong, or else what helps to type.
    required property string trouble
    required property string help
    // In their place while an answer is waited for.
    required property string pending
    required property bool waiting
    // Under a dialog, which has the focus.
    property bool covered: false
    // Whether a finger types, and not a controller.
    property bool touch: false

    signal cancelled
    signal caretRequested(int position)
    signal keyTouched(int finger, int phase, real x, real y)

    // Answers a press that had nowhere to go, in a Controller.Direction.
    function nudge(direction) {
        if (direction === Controller.InPlace)
            field.nudge();
        else
            keyboard.nudge(direction);
    }

    UiText {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: field.top
        anchors.bottomMargin: root.metrics.space5
        width: Math.min(implicitWidth, keyboard.width)
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Title
        text: root.title
    }

    EntryField {
        id: field

        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(keyboard.y / 2 - height / 2)
        width: Math.round(Math.min(root.metrics.textFieldWidth, keyboard.width - (root.touch ? 2 * (cancel.width + root.metrics.space4) : 0)))
        metrics: root.metrics
        entry: root.entry
        title: root.title
        onCaretRequested: position => root.caretRequested(position)
    }

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: field.bottom
        anchors.topMargin: root.metrics.space3
        spacing: root.metrics.iconGap

        Spinner {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.waiting
            metrics: root.metrics
        }

        UiText {
            metrics: root.metrics
            textStyle: UiText.Label
            color: root.trouble !== "" && !root.waiting ? Tokens.textPrimary : Tokens.textSecondary
            text: root.waiting ? root.pending : root.trouble || root.help
        }
    }

    PillButton {
        id: cancel

        visible: root.touch
        anchors.left: keyboard.left
        anchors.leftMargin: keyboard.inset
        anchors.verticalCenter: field.verticalCenter
        metrics: root.metrics
        text: qsTr("Cancel")

        Tap {
            onTapped: root.cancelled()
        }
    }

    Keyboard {
        id: keyboard

        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(root.metrics.contentBottom) - height
        width: Math.round(Math.min(root.metrics.keyboardMaxWidth, root.width - 2 * root.metrics.marginX))
        height: Math.round(Math.min(root.metrics.keyboardMaxHeight, root.metrics.contentBottom - root.metrics.contentTop - root.metrics.textFieldZone))
        opacity: root.waiting ? 0.4 : 1
        metrics: root.metrics
        entry: root.entry
        active: !root.covered && !root.waiting
        buttonLabels: root.buttonLabels
        word: KeyWords.word
        spokenName: KeyWords.spokenName
        onTouched: (finger, phase, x, y) => root.keyTouched(finger, phase, x, y)

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }
}
