import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The picture of a page. While a finer one comes, the one before stays.
Item {
    id: root

    required property WindowMetrics metrics
    // Its address, without the width; empty for none.
    required property string picture
    // How wide it is on the screen, in pixels of the screen.
    required property int wide
    // Some of its rows, or its ink, as `core/src/gallery.rs` reads them.
    property string details
    // Whether it is about to be seen: the others take no memory.
    property bool near: true

    // What it is a page of, when its picture may be made anew: the one before stays
    // until then.
    property string place: ""

    property string shownPicture
    property string shownPlace

    // It could not be read, and nothing came since.
    property bool isMissing: false
    // How long after that it is read again, in milliseconds.
    readonly property int soonest: 2000
    readonly property int latest: 60000

    function load() {
        if (picture !== shownPicture) {
            // Nor the page that was here before.
            if (place === "" || place !== shownPlace || picture === "")
                image.source = "";
            isMissing = false;
            again.interval = soonest;
            shownPicture = picture;
            shownPlace = place;
        }
        if (!near)
            image.source = "";
        else if (picture !== "" && wide > 0)
            image.source = picture + wide + details;
    }

    function reload() {
        const source = image.source;
        image.source = "";
        image.source = source;
    }

    onVisibleChanged: {
        if (visible && isMissing) {
            again.interval = soonest;
            reload();
        }
    }
    onPictureChanged: load()
    onWideChanged: load()
    onDetailsChanged: load()
    onNearChanged: load()
    Component.onCompleted: load()

    Image {
        id: image

        anchors.fill: parent
        retainWhileLoading: true
        cache: false
        onStatusChanged: {
            if (status === Image.Ready)
                root.isMissing = false;
        }
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: image.status === Image.Loading && image.implicitWidth === 0 && !root.isMissing
    }

    // Another picture may be on its way already.
    Timer {
        interval: Tokens.durationSlow
        running: image.status === Image.Error
        onTriggered: root.isMissing = true
    }

    // Its server or its drive may come back: it is read again, less and less often.
    Timer {
        id: again

        interval: root.soonest
        running: image.status === Image.Error
        onTriggered: {
            interval = Math.min(2 * interval, root.latest);
            root.reload();
        }
    }

    Icon {
        anchors.centerIn: parent
        visible: root.isMissing
        name: "warning-circle"
        size: root.metrics.emptyStateIcon
        color: Tokens.textTertiary
    }
}
