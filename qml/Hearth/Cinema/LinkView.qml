pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// Links the application to the server that has the films, a step at a time:
// what is asked on the left, and the answers on the right.
Fading {
    id: root

    required property Linker linker
    // As in Player.
    required property int buttonLabels
    required property bool confirmsRight
    // Under a dialog, which has the hints.
    required property bool covered

    enabled: !covered

    readonly property WindowMetrics metrics: WindowMetrics {
        viewWidth: root.width
        viewHeight: root.height
    }

    // Used on a phone or a tablet, where Jellyfin may be too.
    readonly property bool isHandheld: Touch.typesOnSystem

    function trouble(): string {
        switch (linker.trouble) {
        case Linking.NoTrouble:
            return "";
        case Linking.Unreachable:
            return qsTr("The film server isn't answering.");
        case Linking.Untrusted:
            return qsTr("The certificate of this server cannot be trusted.");
        case Linking.Starting:
            return qsTr("The film server is still starting. Try again in a moment.");
        case Linking.Forbidden:
            return qsTr("The server doesn't let this account in from here.");
        case Linking.NoCodes:
            return qsTr("Quick Connect is turned off on this server. Its owner can turn it on in the settings of Jellyfin.");
        case Linking.WrongPassword:
            return linker.whose ? qsTr("This is not the password.") : qsTr("The name or the password is wrong.");
        case Linking.NoServer:
            return qsTr("There is no film server at this address.");
        case Linking.SameAccount:
            return qsTr("This is your own account. The other person needs theirs.");
        default:
            return qsTr("Something went wrong on the server. Try again.");
        }
    }

    FrameAnimation {
        running: root.linker.ticking
        onTriggered: root.linker.tick()
    }

    Connections {
        target: root.linker

        function onConfirmed() {
            Motion.pressed();
        }
    }

    Bleed {
        Rectangle {
            anchors.fill: parent
            color: Tokens.bgBase
        }
    }

    component Paragraph: UiText {
        width: parent.width
        wrapMode: Text.Wrap
        metrics: root.metrics
    }

    // The question, and what helps to answer it.
    component Question: Column {
        property alias title: title.text
        property alias details: details.text

        x: root.metrics.marginX
        // Over the answers in an upright window.
        y: root.metrics.upright ? 180 * root.metrics.unit : (parent.height - height) / 2
        width: Math.min(800 * root.metrics.unit, root.width - 2 * x)
        spacing: root.metrics.iconGap

        Paragraph {
            id: title

            textStyle: UiText.Display
        }

        Paragraph {
            id: details

            color: Tokens.textSecondary
        }

        Paragraph {
            visible: text !== ""
            text: root.trouble()
        }
    }

    component Pending: Row {
        property alias text: label.text

        spacing: root.metrics.iconGap

        Spinner {
            anchors.verticalCenter: parent.verticalCenter
            metrics: root.metrics
        }

        UiText {
            id: label

            color: Tokens.textSecondary
            metrics: root.metrics
        }
    }

    component Answers: FocusList {
        id: list

        readonly property real rowHeight: Math.max(84 * root.metrics.unit, root.metrics.leastTouch)
        // In an upright window.
        readonly property real under: question.y + question.height + 120 * root.metrics.unit
        // Stands for any other than those above.
        required property string other
        // What they answer.
        required property Item question

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.lineX
        y: root.metrics.upright ? under : (parent.height - height) / 2
        width: root.metrics.upright ? root.width - 2 * root.metrics.lineX : 844 * root.metrics.unit
        height: root.metrics.upright ? Math.min(entries * rowHeight, root.height - under - hints.room) : Math.min(entries, 9) * rowHeight
        clip: true
        entries: root.linker.names.length
        place: root.linker.row
        preferredHighlightBegin: rowHeight
        preferredHighlightEnd: height - rowHeight
        highlightMoveDuration: Tokens.durationBase

        delegate: Item {
            id: line

            required property int index

            readonly property string name: root.linker.names[index] ?? ""

            width: list.width
            height: list.rowHeight

            SettingRow {
                id: row

                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                height: list.rowHeight - 2 * reach
                reach: 6 * root.metrics.unit
                label: line.name || list.other
                focused: line.ListView.isCurrentItem && !Touch.used
                metrics: root.metrics
                onTapped: root.linker.touch(line.index)
            }

            Spinner {
                anchors.right: row.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.verticalCenter: row.verticalCenter
                visible: line.index === list.place && line.name !== "" && root.linker.waiting
                metrics: root.metrics
            }
        }
    }

    Passage {
        anchors.fill: parent
        showing: ["servers", "address", "accounts", "code", "name", "password"][root.linker.step]

        Scene {
            id: scene

            Loader {
                anchors.fill: parent
                sourceComponent: ({
                        servers: servers,
                        address: address,
                        accounts: accounts,
                        code: code,
                        name: name,
                        password: password
                    })[scene.showing]
            }
        }
    }

    Component {
        id: servers

        Item {
            Question {
                id: question

                title: qsTr("Where are your films?")
                details: root.linker.looked && list.count === 1 ? qsTr("No film server has answered yet. Check that yours is on, and on the same network. You can also plug in a USB drive that has films.") : qsTr("Choose the server that has them, or plug in a USB drive.")
            }

            Answers {
                id: list

                question: question
                //: A film server that is not in the list above.
                other: qsTr("Type an address")
            }

            Pending {
                anchors.left: list.left
                anchors.leftMargin: root.metrics.rowPadding
                anchors.bottom: list.top
                anchors.bottomMargin: root.metrics.space4
                visible: list.count === 1
                text: qsTr("Looking on the network…")
            }
        }
    }

    component Typing: TypingView {
        id: typing

        entry: root.linker.entry
        waiting: root.linker.waiting
        covered: root.covered
        buttonLabels: root.buttonLabels
        metrics: root.metrics
        trouble: root.trouble()
        help: ""
        pending: qsTr("Signing in…")
        onRetyped: text => root.linker.retype(text)
        onAccepted: root.linker.acceptTyping()
        onCancelled: root.linker.cancelTyping()
        onCaretRequested: position => root.linker.placeCaret(position)
        onKeyTouched: (finger, phase, x, y) => root.linker.touchKeyboard(finger, phase, x, y)

        Connections {
            target: root.linker

            function onNudged(direction) {
                typing.nudge(direction);
            }
        }
    }

    Component {
        id: address

        Typing {
            title: qsTr("What is the address of your server?")
            //: The address of a film server. Leave both examples as they are.
            help: qsTr("Such as 192.168.1.5 or films.example.org")
            pending: qsTr("Looking for the server…")
            hints: Qt.ImhUrlCharactersOnly
        }
    }

    Component {
        id: name

        Typing {
            title: root.linker.invitation ? qsTr("What is the name of their account?") : qsTr("What is the name of your account?")
        }
    }

    Component {
        id: password

        Typing {
            //: %1 is the name of an account.
            title: root.linker.whose ? qsTr("What is the password of %1?").arg(root.linker.whose) : qsTr("What is the password?")
        }
    }

    Component {
        id: accounts

        Item {
            Question {
                id: question

                title: root.linker.invitation ? qsTr("Who do you watch with?") : qsTr("Which account is yours?")
                details: root.linker.invitation ? qsTr("They will share what they have watched with you, until you choose nobody.") : qsTr("The application will open with it from now on.")
            }

            Answers {
                question: question
                visible: !opening.visible
                //: An account that is not in the list above.
                other: qsTr("Another account")
            }

            Pending {
                id: opening

                x: root.metrics.upright ? root.metrics.marginX : parent.width - 844 * root.metrics.unit - root.metrics.marginX
                y: root.metrics.upright ? question.y + question.height + root.metrics.space7 : (parent.height - height) / 2
                visible: root.linker.waiting && root.linker.names.length === 1
                text: qsTr("Looking for the accounts…")
            }
        }
    }

    Component {
        id: code

        Item {
            Question {
                id: question

                title: {
                    if (root.linker.invitation)
                        return qsTr("The other person enters this code on their phone");
                    //: Jellyfin is on this phone or tablet too, or on something else.
                    return root.isHandheld ? qsTr("Enter this code in Jellyfin") : qsTr("Enter this code on your phone");
                }
                details: {
                    if (root.linker.invitation) {
                        //: Quick Connect is the name of an entry in the settings of Jellyfin, to write as Jellyfin does in this language.
                        return qsTr("They open Jellyfin where they are already signed in, then Quick Connect in its settings.");
                    }
                    if (root.isHandheld) {
                        //: Quick Connect is the name of an entry in the settings of Jellyfin, to write as Jellyfin does in this language.
                        return qsTr("Open Jellyfin where you are already signed in, on another device or in its application, then Quick Connect in its settings.");
                    }
                    //: Quick Connect is the name of an entry in the settings of Jellyfin, to write as Jellyfin does in this language.
                    return qsTr("Open Jellyfin where you are already signed in, then Quick Connect in its settings.");
                }
            }

            Column {
                x: parent.width - width - root.metrics.marginX
                y: root.metrics.upright ? question.y + question.height + root.metrics.space7 : (parent.height - height) / 2
                width: root.metrics.upright ? root.width - 2 * root.metrics.marginX : 844 * root.metrics.unit
                spacing: root.metrics.space3

                UiText {
                    readonly property string digits: root.linker.code
                    readonly property int half: Math.ceil(digits.length / 2)

                    visible: root.linker.trouble === Linking.NoTrouble
                    // In two halves, which are easier to copy.
                    text: `${digits.slice(0, half)} ${digits.slice(half)}`
                    metrics: root.metrics
                    font.pixelSize: 150 * root.metrics.unit
                    lineHeight: 1.1 * font.pixelSize
                }

                Pending {
                    visible: root.linker.trouble === Linking.NoTrouble
                    text: {
                        if (!root.linker.code)
                            return qsTr("Asking the server for a code");
                        if (root.linker.invitation)
                            return qsTr("Waiting for their phone");
                        //: Until it is entered in Jellyfin.
                        return root.isHandheld ? qsTr("Waiting for the code") : qsTr("Waiting for your phone");
                    }
                }

                Item {
                    width: 1
                    height: root.metrics.space4
                }

                Repeater {
                    model: root.linker.instead

                    SettingRow {
                        required property int index
                        required property int modelData

                        x: -root.metrics.rowPadding
                        width: parent.width - (root.metrics.upright ? 2 : 1) * x
                        height: 72 * root.metrics.unit
                        reach: root.metrics.touchReach(height)
                        label: modelData === Linking.TryAgain ? qsTr("Try again") : qsTr("Type a password instead")
                        focused: index === root.linker.row && !Touch.used
                        metrics: root.metrics
                        onTapped: root.linker.touch(index)
                    }
                }
            }
        }
    }

    BackButton {
        // The page that types has its own.
        wanted: !root.linker.entry.open
        metrics: root.metrics
        onChosen: root.linker.touchBack()
    }

    Hints {
        id: hints

        wanted: !root.covered
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
        metrics: root.metrics
        accept: {
            if (root.linker.waiting)
                return "";
            if (!root.linker.entry.open)
                return qsTr("Choose");
            //: Beside the button that types: held on a letter, it shows its accented forms.
            return root.linker.entry.focusHasForms && root.linker.entry.variants.length === 0 ? qsTr("Hold for accents") : "";
        }
        back: {
            if (root.linker.waiting)
                return qsTr("Cancel");
            if (root.linker.step === Linking.Servers && !root.linker.returns)
                //: Closes the application.
                return qsTr("Quit");
            return qsTr("Back");
        }
    }
}
