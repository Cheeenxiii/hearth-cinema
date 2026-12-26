import QtQuick
import Hearth.Design
import Hearth.Kit

// What is read or listened to by its cover, and what is written under it.
Item {
    id: root

    required property Metrics metrics
    // Those of CoverPicture.
    required property list<string> covers
    required property string icon
    required property string title
    property string subtitle
    required property bool focused
    // How high the cover is for its width.
    property real coverShape: 1
    // The cover is a disc.
    property bool round: false
    property bool dimmed: false
    property alias gesturePolicy: tap.gesturePolicy
    // What is over the cover.
    default property alias overlay: picture.overlay

    // A finger touched it, or stayed on it.
    signal chosen
    signal held

    implicitHeight: picture.height + metrics.space3 + 2 * metrics.captionLine

    Tap {
        id: tap

        gesturePolicy: TapHandler.DragThreshold
        onTapped: root.chosen()
        onLongPressed: root.held()
    }

    CoverPicture {
        id: picture

        width: root.width
        height: Math.round(root.coverShape * width)
        metrics: root.metrics
        covers: root.covers
        icon: root.icon
        radius: root.round ? width / 2 : root.metrics.radiusMedium
        dimmed: root.dimmed
        focused: root.focused
        pressed: tap.pressed
    }

    CardWords {
        anchors.top: picture.bottom
        anchors.topMargin: root.metrics.space3
        width: parent.width
        metrics: root.metrics
        title: root.title
        subtitle: root.subtitle
        focused: picture.lit
        centered: root.round
    }
}
