import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The picture of a page. While a finer one comes, the one before stays.
Item {
    id: root

    required property Metrics metrics
    // Its address, without the width; empty for none.
    required property string picture
    // How wide it is on the screen, in pixels of the screen.
    required property int wide
    // Some of its rows, or its ink, as `src/gallery.rs` reads them.
    property string details
    // Whether it is about to be seen: the others take no memory.
    property bool near: true

    // What it is a page of, when its picture may be made anew: the one before stays
    // until then.
    property string place: ""

    property string shownPicture
    property string shownPlace

    function load() {
        if (picture !== shownPicture) {
            // Nor the page that was here before.
            if (place === "" || place !== shownPlace || picture === "")
                image.source = "";
            shownPicture = picture;
            shownPlace = place;
        }
        if (!near)
            image.source = "";
        else if (picture !== "" && wide > 0)
            image.source = `image://reader/${picture}${wide}${details}`;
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
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: image.status === Image.Loading && image.implicitWidth === 0
    }

    // Another picture may be on its way already.
    Timer {
        id: missing

        property bool passed: false

        interval: Tokens.durationSlow
        running: image.status === Image.Error
        onRunningChanged: {
            if (running)
                passed = false;
        }
        onTriggered: passed = true
    }

    Icon {
        anchors.centerIn: parent
        visible: image.status === Image.Error && missing.passed
        name: "warning-circle"
        size: root.metrics.emptyStateIcon
        color: Tokens.textTertiary
    }
}
