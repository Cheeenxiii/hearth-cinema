pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The settings, behind the picture of the viewer, the search and the pages.
Menu {
    id: root

    required property Browser browser

    // The entries are only made again when it changes.
    readonly property bool hasTv: browser.hasTv
    readonly property var viewer: browser.edition > 0 ? browser.viewer() : ({})

    component Entry: MenuEntry {
        required property int page

        metrics: root.metrics
        focused: root.browser.menu === page
        current: root.browser.page === page
        onChosen: root.browser.touch(Browse.MenuEntry, 0, page)
    }
    component SearchEntry: Entry {
        page: Browse.Search
        icon: "magnifying-glass"
    }

    start: Entry {
        // Around the picture, which is on the margin.
        readonly property real padding: 6 * root.metrics.unit

        x: -padding
        y: -padding
        width: height
        height: avatar.height + 2 * padding
        reach: 14 * root.metrics.unit
        page: Browse.Settings

        Avatar {
            id: avatar

            anchors.centerIn: parent
            width: (root.upright ? 88 : 60) * root.metrics.unit
            address: root.viewer.picture ?? ""
        }
    }

    end: [
        MenuEntry {
            anchors.verticalCenter: parent?.verticalCenter
            // Android has a gesture for it.
            visible: Touch.used && Qt.platform.os !== "android"
            focused: false
            //: Closes the application.
            text: qsTr("Quit")
            metrics: root.metrics
            onChosen: root.browser.left()
        },
        SearchEntry {
            visible: root.upright
            disc: true
            reach: 14 * root.metrics.unit
        }
    ]

    SearchEntry {
        visible: !root.upright
    }

    Repeater {
        model: [
            {
                page: Browse.Home,
                icon: "house",
                name: qsTr("Home")
            },
            {
                page: Browse.Films,
                icon: "film-strip",
                name: qsTr("Films")
            },
            {
                page: Browse.Series,
                icon: "monitor-play",
                name: qsTr("Series")
            },
            {
                page: Browse.Tv,
                icon: "television",
                //: The channels of the television.
                name: qsTr("TV")
            },
            {
                page: Browse.MyList,
                icon: "bookmark-simple",
                name: qsTr("My list")
            }
        ].filter(entry => entry.page !== Browse.Tv || root.hasTv)

        Entry {
            required property var modelData

            page: modelData.page
            text: modelData.name
            icon: modelData.icon
            stacked: root.upright
            width: root.upright ? root.entryWidth : implicitWidth
        }
    }
}
