import QtQuick
import Hearth.Design
import Hearth.Cinema

// A title by its poster, or by its name when it has none.
Card {
    id: root

    // As Browser.titleAt() describes it.
    required property var title

    implicitWidth: 200 * metrics.unit
    implicitHeight: 284 * metrics.unit
    address: title.poster ?? ""

    Text {
        anchors.fill: parent
        anchors.margins: root.metrics.space3
        visible: root.status === Image.Null || root.status === Image.Error
        text: root.title.name ?? ""
        textFormat: Text.PlainText
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
        elide: Text.ElideRight
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.captionSize
    }
}
