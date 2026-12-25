import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The cover of a book or of a series.
Card {
    id: root

    // Of KitIcons, where there is no picture.
    property string icon: "books"

    focused: false

    // The first piece of a strip starts at its top.
    verticalAlignment: Image.AlignTop

    PathShape {
        anchors.centerIn: parent
        visible: root.address === "" || root.status === Image.Error
        path: KitIcons.path(root.icon)
        drawingSize: Icons.viewBoxSize
        size: root.metrics.emptyStateIcon
        color: Tokens.textSecondary
    }
}
