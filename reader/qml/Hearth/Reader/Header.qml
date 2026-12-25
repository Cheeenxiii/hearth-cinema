import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The title of a page, and the way back for a finger.
Row {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    property alias title: title.text
    property alias titleWidth: title.width
    property bool overPages: false

    x: metrics.marginX
    // Where the menu of the home has its own.
    y: metrics.upright ? 34 * metrics.unit : metrics.marginTop
    height: (metrics.upright ? 88 : 72) * metrics.unit
    spacing: metrics.space4

    IconPill {
        visible: Touch.used
        metrics: root.metrics
        icon: "caret-left"
        focused: false
        overPages: root.overPages
        onChosen: root.reader.goBack()
    }

    UiText {
        id: title

        anchors.verticalCenter: parent.verticalCenter
        metrics: root.metrics
        textStyle: UiText.Title
        elide: Text.ElideRight
    }
}
