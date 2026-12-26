pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// What stands above the finger that looks for another place: one picture, which
// leaves the film to be seen, with its time and scene.
Column {
    id: root

    required property Player player
    required property Metrics metrics

    spacing: metrics.space3

    Thumbnail {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(420, 236 * root.player.thumbnailProportions) * root.metrics.unit
        height: width / root.player.thumbnailProportions
        visible: root.player.thumbnailCount > 0
        index: root.player.thumbnailAt(root.player.target)
        player: root.player
        metrics: root.metrics
        chosen: true
    }

    SearchPlace {
        anchors.horizontalCenter: parent.horizontalCenter
        player: root.player
        metrics: root.metrics
    }
}
