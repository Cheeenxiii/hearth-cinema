import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// Asks for a line of text: the field, and the keyboard under it.
Item {
    id: root

    required property Linker linker
    required property int buttonLabels
    required property Metrics metrics
    required property string title
    // Under the field: what went wrong, or else what helps to type.
    required property string trouble
    required property string help
    // While the server is to answer.
    required property string pending

    UiText {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: field.top
        anchors.bottomMargin: root.metrics.space5
        width: Math.min(implicitWidth, keyboard.width)
        text: root.title
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Title
    }

    EntryField {
        id: field

        anchors.horizontalCenter: parent.horizontalCenter
        y: 230 * root.metrics.unit
        width: Math.round(root.metrics.textFieldWidth)
        metrics: root.metrics
        entry: root.linker.entry
        title: root.title
    }

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: field.bottom
        anchors.topMargin: root.metrics.space3
        spacing: root.metrics.iconGap

        Spinner {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.linker.waiting
            metrics: root.metrics
        }

        UiText {
            text: root.linker.waiting ? root.pending : root.trouble || root.help
            color: root.trouble && !root.linker.waiting ? Tokens.textPrimary : Tokens.textSecondary
            metrics: root.metrics
        }
    }

    Keyboard {
        id: keyboard

        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(root.metrics.contentBottom) - height
        width: Math.round(Math.min(root.metrics.keyboardMaxWidth, root.width - 2 * root.metrics.marginX))
        height: Math.round(root.metrics.keyboardMaxHeight)
        opacity: root.linker.waiting ? 0.4 : 1
        metrics: root.metrics
        entry: root.linker.entry
        buttonLabels: root.buttonLabels
        active: !root.linker.waiting
        word: KeyWords.word
        spokenName: KeyWords.spokenName

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    Connections {
        target: root.linker

        function onNudged(direction) {
            if (direction === Controller.InPlace)
                field.nudge();
            else
                keyboard.nudge(direction);
        }
    }
}
