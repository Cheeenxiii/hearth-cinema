import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The song that plays, at the top of its words or of the queue in an upright window.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    // After the way back.
    x: metrics.marginX + (Touch.used ? 72 * metrics.unit : 0)
    y: 34 * metrics.unit
    width: parent.width - x - metrics.marginX
    height: 88 * metrics.unit

    CardPicture {
        id: cover

        width: root.height
        height: width
        radius: root.metrics.radiusSmall
        metrics: root.metrics
        address: root.music.song.cover ?? ""

        NoCover {
            visible: cover.address === "" || cover.status === Image.Error
        }
    }

    Column {
        anchors.left: cover.right
        anchors.leftMargin: root.metrics.space4
        anchors.right: toggle.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter

        UiText {
            width: parent.width
            elide: Text.ElideRight
            metrics: root.metrics
            text: root.music.song.title ?? ""
        }

        UiText {
            width: parent.width
            visible: text !== ""
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Caption
            color: Tokens.textSecondary
            text: root.music.song.artist ?? ""
        }
    }

    ToggleButton {
        id: toggle

        // Its icon ends on the margin.
        anchors.right: parent.right
        anchors.rightMargin: -20 * root.metrics.unit
        music: root.music
        metrics: root.metrics
    }
}
