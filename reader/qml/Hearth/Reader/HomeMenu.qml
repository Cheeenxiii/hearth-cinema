pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The settings, the search, the home and the categories.
Menu {
    id: root

    required property Reader reader
    required property bool focused

    readonly property var view: reader.home

    // A finger is back from the rows to the first of them.
    signal risen

    component Entry: MenuEntry {
        required property int place

        metrics: root.metrics
        focused: root.focused && root.view.top === place
        onChosen: root.reader.choose(0, place)
    }
    component SearchEntry: Entry {
        place: 1
        icon: "magnifying-glass"
    }

    start: Entry {
        place: 0
        disc: root.upright
        width: height
        reach: (root.upright ? 14 : 20) * root.metrics.unit
        icon: "gear-six"
    }

    end: SearchEntry {
        visible: root.upright
        disc: true
        reach: 14 * root.metrics.unit
    }

    SearchEntry {
        visible: !root.upright
    }

    Entry {
        place: 2
        stacked: root.upright
        current: true
        width: root.upright ? Math.max(root.entryWidth, implicitWidth) : implicitWidth
        icon: "house"
        text: qsTr("Home")
        onChosen: root.risen()
    }

    Repeater {
        // All but the settings, the search and the home before them.
        model: root.view.tops - 3

        Entry {
            required property int index

            readonly property var category: root.view, root.reader.homeTopAt(place)

            place: index + 3
            //: All the comics of a drive that is plugged in.
            text: category.name ?? qsTr("USB drive")
            icon: category.name === undefined ? "usb" : "books"
            stacked: root.upright
            width: root.upright ? Math.max(root.entryWidth, implicitWidth) : implicitWidth
        }
    }
}
