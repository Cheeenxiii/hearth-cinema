import QtQuick
import Hearth.Design
import Hearth.Kit

// A line of text that the keyboard of the system types, looking as EntryField.
Rectangle {
    id: root

    required property WindowMetrics metrics
    // What the application holds, which may refuse some of what is typed. That
    // of a password is never shown again.
    required property string text
    required property string title
    // Shown while there is nothing.
    property string placeholder: ""
    property bool password: false
    property bool held: false
    property alias inputMethodHints: input.inputMethodHints
    property int enterKey: Qt.EnterKeyDone

    // The whole text, after each change.
    signal edited(string text)
    signal accepted

    // With the word that the keyboard still changes.
    readonly property string typed: input.text.slice(0, input.cursorPosition) + input.preeditText + input.text.slice(input.cursorPosition)
    property bool revealed: false
    // Its text comes from the application.
    property bool settling: false

    function open(): void {
        input.forceActiveFocus();
        Qt.inputMethod.show();
    }

    function put(text: string): void {
        settling = true;
        input.text = text;
        settling = false;
    }

    // Shows what the application holds. Of a password, it only tells how long it is.
    function follow(): void {
        const held = password ? Array.from(typed).slice(0, Array.from(text).length).join("") : text;
        if (held !== typed)
            put(held);
    }

    // Another question is asked.
    function renew(): void {
        revealed = false;
        put(password ? "" : text);
    }

    // Forgets a password that the field cannot show, typed another way.
    function forget(): void {
        if (password && !held && typed === "" && text !== "")
            edited("");
    }

    implicitHeight: Math.max(metrics.textFieldHeight, input.implicitHeight + 2 * metrics.space3)
    radius: metrics.radiusMedium
    color: Tokens.bgRaised
    border.color: Tokens.strokeStrong
    border.width: Math.max(1, Math.round(metrics.focusFrameWidth / 2))

    onTypedChanged: {
        if (settling)
            return;
        edited(typed);
        follow();
    }
    onTextChanged: {
        if (!password)
            follow();
    }
    onTitleChanged: renew()
    onPasswordChanged: renew()
    onHeldChanged: {
        if (held && input.activeFocus)
            Qt.inputMethod.hide();
        forget();
    }
    Component.onCompleted: {
        renew();
        forget();
    }
    Component.onDestruction: {
        if (input.activeFocus)
            Qt.inputMethod.hide();
    }

    TextInput {
        id: input

        anchors.left: parent.left
        anchors.right: end.left
        anchors.leftMargin: root.metrics.rowPadding
        height: parent.height
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        readOnly: root.held
        echoMode: root.password && !root.revealed ? TextInput.Password : TextInput.Normal
        inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
        EnterKey.type: root.enterKey
        color: Tokens.textPrimary
        selectionColor: Tokens.accent
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.headingSize

        // The keys go no further: those of the application would type again.
        Keys.onReturnPressed: root.accepted()
        Keys.onEnterPressed: root.accepted()
        Keys.onReleased: event => event.accepted = true

        Accessible.name: root.title
    }

    UiText {
        anchors.left: input.left
        anchors.right: input.right
        anchors.verticalCenter: parent.verticalCenter
        visible: root.typed === ""
        text: root.placeholder
        color: Tokens.textSecondary
        elide: Text.ElideRight
        metrics: root.metrics
        font.pixelSize: root.metrics.headingSize
    }

    // Shows a password, and erases anything else.
    Item {
        id: end

        anchors.right: parent.right
        width: root.metrics.iconRow + 2 * root.metrics.rowPadding
        height: parent.height
        visible: root.typed !== "" && !root.held

        Icon {
            anchors.centerIn: parent
            name: root.password ? root.revealed ? "eye-slash" : "eye" : "x"
            size: root.metrics.iconRow
            color: Tokens.textSecondary
        }

        Tap {
            onTapped: {
                if (root.password) {
                    root.revealed = !root.revealed;
                    return;
                }
                Qt.inputMethod.reset();
                input.clear();
                root.open();
            }
        }

        Accessible.role: Accessible.Button
        Accessible.name: root.password ? KeyWords.spokenName(TextEntryView.RevealKey, "", 0, false, root.revealed) : KeyWords.spokenName(TextEntryView.BackspaceKey, "", 0, false, false)
    }
}
