pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// Links the application to the server that has the films, a step at a time:
// what is asked on the left, and the answers on the right.
Fading {
    id: root

    required property Linker linker
    // As in Player.
    required property int buttonLabels
    required property bool confirmsRight

    readonly property Metrics metrics: Metrics {
        viewHeight: root.height
        uiScale: 1
    }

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
        default:
            return qsTr("Something went wrong on the server. Try again.");
        }
    }

    Connections {
        target: root.linker

        function onConfirmed() {
            Motion.pressed();
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Tokens.bgBase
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
        anchors.verticalCenter: parent.verticalCenter
        width: 800 * root.metrics.unit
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

    component Answers: ListView {
        id: list

        readonly property real rowHeight: 84 * root.metrics.unit

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        anchors.verticalCenter: parent.verticalCenter
        width: 844 * root.metrics.unit
        height: Math.min(count, 9) * rowHeight
        clip: true
        interactive: false
        model: root.linker.names
        currentIndex: root.linker.row
        highlightRangeMode: ListView.ApplyRange
        preferredHighlightBegin: rowHeight
        preferredHighlightEnd: height - rowHeight
        highlightMoveDuration: Tokens.durationBase
        highlightMoveVelocity: -1

        delegate: Item {
            id: line

            required property string modelData

            width: list.width
            height: list.rowHeight

            SettingRow {
                id: row

                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                height: 72 * root.metrics.unit
                //: An account that is not in the list above.
                label: line.modelData || qsTr("Another account")
                focused: line.ListView.isCurrentItem
                metrics: root.metrics
            }

            Spinner {
                anchors.right: row.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.verticalCenter: row.verticalCenter
                visible: row.focused && root.linker.waiting
                metrics: root.metrics
            }
        }
    }

    Passage {
        anchors.fill: parent
        showing: ["servers", "accounts", "code"][root.linker.step]

        Scene {
            id: scene

            Loader {
                anchors.fill: parent
                sourceComponent: ({
                        servers: servers,
                        accounts: accounts,
                        code: code
                    })[scene.showing]
            }
        }
    }

    Component {
        id: servers

        Item {
            Question {
                title: qsTr("Where are your films?")
                details: root.linker.looked && list.count === 0 ? qsTr("No film server has answered yet. Check that yours is on, and on the same network. You can also plug in a USB drive that has films.") : qsTr("Choose the server that has them, or plug in a USB drive.")
            }

            Answers {
                id: list
            }

            Pending {
                anchors.left: list.left
                anchors.verticalCenter: parent.verticalCenter
                visible: list.count === 0
                text: qsTr("Looking on the network…")
            }
        }
    }

    Component {
        id: accounts

        Item {
            Question {
                title: qsTr("Which account is yours?")
                details: qsTr("The application will open with it from now on.")
            }

            Answers {}
        }
    }

    Component {
        id: code

        Item {
            Question {
                title: qsTr("Enter this code on your phone")
                //: Quick Connect is the name of an entry in the settings of Jellyfin, to write as Jellyfin does in this language.
                details: qsTr("Open Jellyfin where you are already signed in, then Quick Connect in its settings.")
            }

            Column {
                x: parent.width - width - root.metrics.marginX
                anchors.verticalCenter: parent.verticalCenter
                width: 844 * root.metrics.unit
                visible: root.linker.trouble === Linking.NoTrouble
                spacing: root.metrics.space3

                UiText {
                    readonly property string digits: root.linker.code
                    readonly property int half: Math.ceil(digits.length / 2)

                    // In two halves, which are easier to copy.
                    text: `${digits.slice(0, half)} ${digits.slice(half)}`
                    metrics: root.metrics
                    font.pixelSize: 150 * root.metrics.unit
                    lineHeight: 1.1 * font.pixelSize
                }

                Pending {
                    text: root.linker.code ? qsTr("Waiting for your phone") : qsTr("Asking the server for a code")
                }
            }
        }
    }

    Hints {
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
        metrics: root.metrics
        accept: {
            if (root.linker.waiting)
                return "";
            if (root.linker.step === Linking.Code)
                return root.linker.trouble === Linking.NoTrouble ? "" : qsTr("Try again");
            return root.linker.names.length > 0 ? qsTr("Select") : "";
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
