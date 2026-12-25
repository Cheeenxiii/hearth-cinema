pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The pages of what there is to play.
Menu {
    id: root

    required property Music music

    Repeater {
        model: root.music.browse.entries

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
