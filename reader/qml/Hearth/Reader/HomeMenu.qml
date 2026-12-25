pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The settings, the search, the categories, and the way out for a finger.
Menu {
    id: root

    required property Reader reader
    required property bool focused

    readonly property var view: reader.home

    component Entry: MenuEntry {
        required property int place

        metrics: root.metrics
        focused: root.focused && root.view.top === place
        onChosen: root.reader.choose(0, place)
    }

    start: Entry {
        place: 0
        width: height
        icon: "gear-six"
    }

    end: Entry {
        place: root.view.tops - 1
        text: qsTr("Quit")
    }

    Entry {
        place: 1
        icon: "magnifying-glass"
    }

    Repeater {
        // All but the settings and the search before them, and the way out.
        model: root.view.tops - 3

        Entry {
            required property int index

            readonly property var category: root.view, root.reader.homeTopAt(place)

            place: index + 2
            //: All the comics of a drive that is plugged in.
            text: category.name ?? qsTr("USB drive")
        }
    }
}
