import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// A title by its poster, or else by its name, over its backdrop if it has one.
Card {
    id: root

    // As Browser.titleAt() describes it.
    required property var title

    readonly property bool hasPoster: title.poster !== undefined && title.poster !== unreadable
    // The address of a poster that cannot be shown.
    property string unreadable

    address: (hasPoster ? title.poster : title.backdrop) ?? ""
    onStatusChanged: {
        if (hasPoster && status === Image.Error)
            unreadable = title.poster;
    }
    pictureWidth: hasPoster ? width : height * 16 / 9

    Shade {
        visible: !root.hasPoster && root.status === Image.Ready
    }

    UiText {
        anchors.fill: parent
        anchors.margins: root.metrics.space3
        visible: !root.hasPoster
        text: root.title.name ?? ""
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: root.hasPoster ? Text.AlignTop : Text.AlignBottom
        wrapMode: Text.Wrap
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
