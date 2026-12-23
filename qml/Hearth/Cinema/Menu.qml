pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The viewer, whose settings are behind their picture; the search and the pages,
// in the middle of the top; and the time.
Item {
    id: root

    required property Browser browser
    required property Metrics metrics

    // The entries are only made again when it changes.
    readonly property bool hasTv: browser.hasTv
    readonly property var viewer: browser.edition > 0 ? browser.viewer() : ({})

    // How an entry shows that it has the focus, or that its page is open.
    component Entry: Rectangle {
        required property int page

        readonly property bool focused: root.browser.menu === page

        height: 60 * root.metrics.unit
        radius: height / 2
        color: {
            if (focused)
                return Tokens.focusFill;
            return root.browser.page === page ? Qt.rgba(1, 1, 1, 0.2) : "transparent";
        }
    }

    Entry {
        readonly property real padding: 6 * root.metrics.unit

        x: root.metrics.marginX - padding
        y: 34 * root.metrics.unit - padding
        width: height
        height: avatar.height + 2 * padding
        page: Browse.Settings

        Avatar {
            id: avatar

            anchors.centerIn: parent
            width: 60 * root.metrics.unit
            address: root.viewer.picture ?? ""
        }
    }

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 34 * root.metrics.unit
        spacing: root.metrics.space1

        Entry {
            page: Browse.Search
            width: 86 * root.metrics.unit

            PathShape {
                anchors.centerIn: parent
                path: CinemaIcons.path("magnifying-glass")
                drawingSize: Icons.viewBoxSize
                size: root.metrics.iconRow
                color: parent.focused ? Tokens.textOnFocus : Tokens.textPrimary
            }
        }

        Repeater {
            model: [
                {
                    page: Browse.Home,
                    name: qsTr("Home")
                },
                {
                    page: Browse.Films,
                    name: qsTr("Films")
                },
                {
                    page: Browse.Series,
                    name: qsTr("Series")
                },
                {
                    page: Browse.Tv,
                    //: The channels of the television.
                    name: qsTr("TV")
                },
                {
                    page: Browse.MyList,
                    name: qsTr("My list")
                }
            ].filter(entry => entry.page !== Browse.Tv || root.hasTv)

            Entry {
                id: entry

                required property var modelData

                page: modelData.page
                width: label.width + 52 * root.metrics.unit

                UiText {
                    id: label

                    anchors.centerIn: parent
                    text: entry.modelData.name
                    color: entry.focused ? Tokens.textOnFocus : Tokens.textPrimary
                    metrics: root.metrics
                    textStyle: UiText.Body
                }
            }
        }
    }

    UiText {
        id: clock

        property date now: new Date()

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        y: 38 * root.metrics.unit
        text: now.toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
        metrics: root.metrics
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
