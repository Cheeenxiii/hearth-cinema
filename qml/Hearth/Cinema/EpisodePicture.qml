import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The picture of an episode, with its place in the series and how much of it is
// watched.
Card {
    id: root

    // As Browser.episodeAt() describes it.
    required property var episode

    // The number of the episode, and its name.
    readonly property string name: {
        const name = episode.name ?? "";
        if (episode.episode === undefined)
            return name;
        if (!name)
            //: The number of an episode that has no name.
            return qsTr("Episode %1").arg(episode.episode);
        //: The number of an episode, and its name.
        return qsTr("%1. %2").arg(episode.episode).arg(name);
    }

    address: episode.still ?? ""

    Rectangle {
        anchors.fill: parent
        visible: place.visible
        gradient: Gradient {
            GradientStop {
                position: 0.5
                color: Qt.rgba(0, 0, 0, 0)
            }
            GradientStop {
                position: 1
                color: Qt.rgba(0, 0, 0, 0.7)
            }
        }
    }

    UiText {
        id: place

        x: 18 * root.metrics.unit
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 22 * root.metrics.unit
        visible: root.episode.season !== undefined
        //: The season and the episode of a series.
        text: qsTr("S%1 E%2").arg(root.episode.season).arg(root.episode.episode)
        metrics: root.metrics
        textStyle: UiText.Caption
    }

    ProgressLine {
        anchors.bottom: parent.bottom
        width: parent.width
        height: root.metrics.space2
        visible: root.episode.progress !== undefined
        progress: root.episode.progress ?? 0
    }
}
