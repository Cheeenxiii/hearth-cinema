pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The pages, in the middle of the top, and the time.
Item {
    id: root

    required property Browser browser
    required property Metrics metrics

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 34 * root.metrics.unit
        spacing: root.metrics.space1

        Repeater {
            // In the order of Browse.Page.
            model: [qsTr("Home"), qsTr("Films"), qsTr("Series")]

            Rectangle {
                id: entry

                required property int index
                required property string modelData

                readonly property bool focused: root.browser.menu === index

                width: label.width + 52 * root.metrics.unit
                height: 60 * root.metrics.unit
                radius: height / 2
                color: {
                    if (focused)
                        return Tokens.focusFill;
                    return root.browser.page === index ? Qt.rgba(1, 1, 1, 0.2) : "transparent";
                }

                Text {
                    id: label

                    anchors.centerIn: parent
                    text: entry.modelData
                    color: entry.focused ? Tokens.textOnFocus : Tokens.textPrimary
                    font.family: Tokens.fontFamily
                    font.weight: Tokens.fontWeight
                    font.pixelSize: root.metrics.bodySize
                }
            }
        }
    }

    Text {
        id: clock

        property date now: new Date()

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        y: 38 * root.metrics.unit
        text: now.toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.clockSize

        Timer {
            interval: 1000
            repeat: true
            running: root.visible
            triggeredOnStart: true
            onTriggered: clock.now = new Date()
        }
    }
}
