pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The pictures of the film around the place that the buttons look for, with its
// time and scene above.
Item {
    id: root

    required property Player player
    required property Metrics metrics
    required property bool shown

    // A tall film has narrower pictures, not higher ones.
    readonly property real thumbnailWidth: Math.min(480, 270 * player.thumbnailProportions) * metrics.unit

    height: thumbnailWidth / player.thumbnailProportions
    opacity: shown ? 1 : 0

    Behavior on opacity {
        NumberAnimation {
            duration: Tokens.durationBase
        }
    }

    ListView {
        id: list

        anchors.fill: parent
        orientation: ListView.Horizontal
        interactive: false
        model: root.player.thumbnailCount
        // Neighbours are drawn smaller, which leaves the space between them.
        spacing: -34 * root.metrics.unit
        preferredHighlightBegin: (width - root.thumbnailWidth) / 2
        preferredHighlightEnd: preferredHighlightBegin + root.thumbnailWidth
        highlightRangeMode: ListView.StrictlyEnforceRange
        highlightMoveDuration: root.opacity > 0 ? Tokens.durationFast : 0

        delegate: Thumbnail {
            width: root.thumbnailWidth
            height: list.height
            z: chosen ? 1 : 0
            player: root.player
            metrics: root.metrics
            chosen: ListView.isCurrentItem
        }

        Binding on currentIndex {
            when: root.shown
            value: root.player.thumbnailAt(root.player.target)
            restoreMode: Binding.RestoreNone
        }
    }

    SearchPlace {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.top
        anchors.bottomMargin: root.metrics.space4
        player: root.player
        metrics: root.metrics
    }
}
