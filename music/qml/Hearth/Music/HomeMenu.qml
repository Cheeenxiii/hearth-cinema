pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The settings, the search, and the pages of what there is to play.
Menu {
    id: root

    required property Music music

    hasPages: music.browse.pages > 0

    component SearchEntry: MenuEntry {
        metrics: root.metrics
        icon: "magnifying-glass"
        focused: root.music.browse.entry === Browse.Search
        current: root.music.browse.section === Browse.Search
        onChosen: root.music.touch(Touching.Page, Browse.Search, 0)
    }

    start: MenuEntry {
        width: height
        metrics: root.metrics
        disc: root.upright
        icon: "gear-six"
        focused: root.music.browse.onSettings === true
        reach: (root.upright ? 14 : 20) * root.metrics.unit
        onChosen: root.music.touch(Touching.Settings, 0, 0)
    }

    end: SearchEntry {
        visible: root.upright && root.hasPages
        disc: true
        reach: 14 * root.metrics.unit
    }

    SearchEntry {
        visible: !root.upright && root.hasPages
    }

    Repeater {
        model: [
            {
                page: Browse.Home,
                icon: "house",
                name: qsTr("Home"),
                shown: root.music.browse.albums > 0
            },
            {
                page: Browse.Albums,
                icon: "disc",
                name: qsTr("Albums"),
                shown: root.music.browse.albums > 0
            },
            {
                page: Browse.Artists,
                icon: "user",
                name: qsTr("Artists"),
                shown: root.music.browse.artists > 0
            },
            {
                page: Browse.Playlists,
                icon: "list-bullets",
                name: qsTr("Playlists"),
                shown: root.music.browse.playlists > 0
            }
        ]

        MenuEntry {
            required property var modelData

            metrics: root.metrics
            visible: modelData.shown
            focused: root.music.browse.entry === modelData.page
            current: root.music.browse.section === modelData.page
            text: modelData.name
            icon: modelData.icon
            stacked: root.upright
            width: root.upright ? root.entryWidth : implicitWidth
            onChosen: root.music.touch(Touching.Page, modelData.page, 0)
        }
    }
}
