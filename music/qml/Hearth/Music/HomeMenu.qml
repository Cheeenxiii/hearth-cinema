pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The settings, and the pages of what there is to play.
Menu {
    id: root

    required property Music music

    start: MenuEntry {
        width: height
        metrics: root.metrics
        icon: "gear-six"
        focused: root.music.browse.onSettings === true
    }

    Repeater {
        model: root.music.browse.pages

        MenuEntry {
            // As a Browse.Section.
            required property int index

            metrics: root.metrics
            focused: root.music.browse.entry === index
            current: root.music.browse.section === index
            text: [qsTr("Home"), qsTr("Albums"), qsTr("Artists")][index]
        }
    }
}
