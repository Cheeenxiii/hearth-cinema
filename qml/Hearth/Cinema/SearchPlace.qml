import QtQuick
import Hearth.Design
import Hearth.Cinema

// The time and the scene of the place that is looked for.
Column {
    id: root

    required property Player player
    required property Metrics metrics

    readonly property bool searching: player.target >= 0
    readonly property int scene: searching ? player.sceneAt(player.target) : 0

    UiText {
        anchors.horizontalCenter: parent.horizontalCenter
        text: {
            if (!root.searching)
                return "";
            if (!root.player.live)
                return root.player.clock(root.player.target);
            const behind = root.player.behind(root.player.target);
            //: A moment of a channel that can still be watched: %1 is a time such as 4:20.
            return behind > 0 ? qsTr("%1 ago").arg(root.player.clock(behind)) : qsTr("Live");
        }
        metrics: root.metrics
        textStyle: UiText.Title
        font.features: ({
                "tnum": 1
            })
    }

    UiText {
        anchors.horizontalCenter: parent.horizontalCenter
        visible: root.scene > 0
        //: %1 is the number of the scene, or chapter, in the film.
        text: qsTr("Scene %1").arg(root.scene)
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Label
    }
}
