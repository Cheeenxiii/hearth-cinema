import QtQuick
import Hearth.Design
import Hearth.Kit

// Asks for a line of text: the field, and the keyboard under it. A finger uses the
// keyboard of the system where it has one.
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
    // Of the keyboard of the system.
    property int hints: Qt.ImhNone
    property int enterKey: Qt.EnterKeyDone

    // Nothing fits beside the field of an upright window.
    readonly property bool upright: height > width

    signal cancelled
    signal caretRequested(int position)
    // By the keyboard of the system: the whole text.
    signal retyped(string text)
    signal accepted
    signal keyTouched(int finger, int phase, real x, real y)

    // Answers a press that had nowhere to go, in a Controller.Direction.
    function nudge(direction) {
        if (direction === Controller.InPlace)
            (field.item as EntryField)?.nudge();
        else
            keyboard.nudge(direction);
    }

    UiText {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: field.top
        anchors.bottomMargin: root.metrics.space5
        width: Math.min(implicitWidth, keyboard.width)
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Title
        text: root.title
    }

    // Only the one that is used: that of Hearth is read only, and Qt looks into
    // the clipboard for such a field, which Android tells the user.
    Loader {
        id: field

        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round((Touch.typesOnSystem ? 0.44 * root.height : keyboard.y) / 2 - height / 2)
        width: Math.round(Math.min(root.metrics.textFieldWidth, keyboard.width - (Touch.used && !root.upright ? 2 * (cancel.width + root.metrics.space4) : 0)))
        active: !Touch.typesOnSystem || root.entry.open
        sourceComponent: Touch.typesOnSystem ? ofSystem : ofHearth
    }

    Component {
        id: ofHearth

        EntryField {
            metrics: root.metrics
            entry: root.entry
            title: root.title
            onCaretRequested: position => root.caretRequested(position)
        }
    }

    Component {
        id: ofSystem

        SystemField {
            metrics: root.metrics
            text: root.entry.text
            title: root.title
            password: root.entry.password
            held: root.waiting || root.covered
            inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | root.hints | (password ? Qt.ImhSensitiveData : 0)
            enterKey: root.enterKey
            onEdited: text => root.retyped(text)
            onAccepted: root.accepted()
            // For another question, or for what was refused. Later, since the system
            // closes its keyboard after Enter, and opens none before one can write.
            onHeldChanged: Qt.callLater(ask)
            onTitleChanged: Qt.callLater(ask)
            Component.onCompleted: ask()

            function ask(): void {
                if (!held)
                    open();
            }
        }
    }

    Row {
        id: words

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
            width: Math.min(implicitWidth, keyboard.width)
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            metrics: root.metrics
            textStyle: UiText.Label
            color: root.trouble !== "" && !root.waiting ? Tokens.textPrimary : Tokens.textSecondary
            text: root.waiting ? root.pending : root.trouble || root.help
        }
    }

    // The keyboard of the system may be closed.
    PillButton {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: words.bottom
        anchors.topMargin: root.metrics.space5
        visible: Touch.typesOnSystem && !root.waiting
        held: !root.entry.ready
        metrics: root.metrics
        text: KeyWords.word(TextEntryView.DoneKey, false)

        Tap {
            margin: root.metrics.space3 / 2
            onTapped: root.accepted()
        }
    }

    PillButton {
        id: cancel

        visible: Touch.used && !root.upright
        anchors.left: keyboard.left
        anchors.leftMargin: keyboard.inset
        anchors.verticalCenter: field.verticalCenter
        metrics: root.metrics
        text: qsTr("Cancel")

        Tap {
            onTapped: root.cancelled()
        }
    }

    BackButton {
        wanted: Touch.used && root.upright
        metrics: root.metrics
        onChosen: root.cancelled()
    }

    Keyboard {
        id: keyboard

        visible: !Touch.typesOnSystem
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
