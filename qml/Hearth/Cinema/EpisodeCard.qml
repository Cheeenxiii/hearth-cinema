import QtQuick
import Hearth.Design
import Hearth.Cinema

// An episode beside others, in the player.
Item {
    id: root

    // As Browser.besideAt() describes it.
    required property var episode
    // It is the one that plays.
    required property bool current
    required property bool focused
    required property Metrics metrics

    EpisodePicture {
        id: picture

        width: parent.width
        height: 220 * root.metrics.unit
        episode: root.episode
        focused: root.focused
        metrics: root.metrics

        WatchingNow {
            visible: root.current
            metrics: root.metrics
        }
    }

    UiText {
        anchors.top: picture.bottom
        anchors.topMargin: 18 * root.metrics.unit
        width: parent.width
        text: picture.name
        elide: Text.ElideRight
        color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Label
    }
}
