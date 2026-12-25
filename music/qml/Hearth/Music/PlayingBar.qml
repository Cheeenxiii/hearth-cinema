import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What plays, at the bottom of what there is to play, and the button that goes
// there.
Rectangle {
    id: root

    required property Music music
    required property Metrics metrics

    width: 514 * metrics.unit
    height: 80 * metrics.unit
    radius: metrics.radiusMedium
    color: Tokens.bgElevated

    CardPicture {
        id: cover

        x: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        width: 56 * root.metrics.unit
        height: width
        radius: root.metrics.radiusSmall
        metrics: root.metrics
        address: root.music.song.cover ?? ""

        NoCover {
            visible: parent.address === "" || cover.status === Image.Error
        }
    }

    UiText {
        anchors.left: cover.right
        anchors.leftMargin: root.metrics.space3
        anchors.right: glyph.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
        textStyle: UiText.Label
        elide: Text.ElideRight
        text: root.music.song.title ?? ""
    }

    ButtonGlyph {
        id: glyph

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.space4
        anchors.verticalCenter: parent.verticalCenter
        name: ControllerGlyphs.glyph(Controller.TopButton, root.music.buttonLabels)
        size: root.metrics.glyphSize
        color: Tokens.textPrimary
    }

    ProgressBar {
        anchors.left: cover.right
        anchors.leftMargin: root.metrics.space3
        anchors.right: glyph.left
        anchors.rightMargin: root.metrics.space3
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.metrics.space2
        height: root.metrics.space1
        music: root.music
    }
}
