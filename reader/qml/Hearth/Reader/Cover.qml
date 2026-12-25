import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The cover of a book or of a series.
CardPicture {
    id: root

    // Of ReaderIcons, where there is no picture.
    property string icon: "books"

    // The first piece of a strip starts at its top.
    verticalAlignment: Image.AlignTop

    PathShape {
        anchors.centerIn: parent
        visible: root.address === "" || root.status === Image.Error
        path: ReaderIcons.path(root.icon)
        drawingSize: Icons.viewBoxSize
        size: root.metrics.emptyStateIcon
        color: Tokens.textSecondary
    }
}
