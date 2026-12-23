import QtQuick
import Hearth.Design
import Hearth.Cinema

// A title by its poster, or by its name when it has none.
Card {
    id: root

    // As Browser.titleAt() describes it.
    required property var title

    address: title.poster ?? ""

    UiText {
        anchors.fill: parent
        anchors.margins: root.metrics.space3
        visible: root.status === Image.Null || root.status === Image.Error
        text: root.title.name ?? ""
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.Wrap
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
