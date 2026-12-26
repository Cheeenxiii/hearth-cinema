import QtQuick
import Hearth.Design
import Hearth.Kit

// The menu over a home: the settings on the left, the search and the pages in the
// middle, and the time. In an upright window, the pages are at the bottom, under
// the thumb.
Item {
    id: root

    required property Metrics metrics
    // Made of MenuEntry, as the two others.
    default property alias pages: pages.data
    property alias start: start.data
    // Before the time.
    property alias end: end.data
    property bool upright: false
    // Without any, nothing is at the bottom.
    property bool hasPages: true

    // How far down the page is under it.
    property real scrolled: 0

    // Where the page starts under what is at the top.
    readonly property real headHeight: start.y + start.height
    // What the pages take at the bottom of an upright window.
    readonly property real footHeight: upright && hasPages ? 148 * metrics.unit : 0
    // How wide they are there together, and each of them.
    readonly property real uprightWidth: width - 2 * metrics.space3
    readonly property real entryWidth: uprightWidth / Math.max(1, Array.from(pages.children).filter(entry => entry.visible && entry.stacked).length)

    readonly property Item focusedPage: Array.from(pages.children).find(entry => entry.focused === true) ?? null

    anchors.fill: parent

    // The pages slide to have it in the middle when there are too many of them.
    function follow(): void {
        if (focusedPage === null)
            return;
        const wanted = focusedPage.x + (focusedPage.width - middle.width) / 2;
        middle.contentX = Math.max(0, Math.min(wanted, middle.contentWidth - middle.width));
    }

    onFocusedPageChanged: follow()

    TopShade {
        visible: root.upright
        metrics: root.metrics
        scrolled: root.scrolled
    }

    Item {
        id: start

        x: root.metrics.marginX
        y: 34 * root.metrics.unit
        width: childrenRect.width
        height: (root.upright ? 88 : 60) * root.metrics.unit
    }

    Rectangle {
        anchors.top: parent.bottom
        anchors.topMargin: -root.footHeight
        x: -SafeArea.left
        width: parent.width + SafeArea.left + SafeArea.right
        height: root.footHeight + SafeArea.bottom
        visible: root.footHeight > 0
        color: Tokens.bgElevated

        // Nothing under it is touched.
        Tap {
            gesturePolicy: TapHandler.ReleaseWithinBounds
        }
    }

    Flickable {
        id: middle

        readonly property real from: start.x + start.width + root.metrics.space3
        readonly property real to: end.x - root.metrics.space3

        x: root.upright ? root.metrics.space3 : Math.max(from, Math.min((root.width - width) / 2, to - width))
        y: root.upright ? root.height - root.footHeight + root.metrics.space3 : start.y
        width: root.upright ? root.uprightWidth : Math.min(contentWidth, to - from)
        height: root.upright ? root.footHeight : start.height
        contentWidth: pages.width
        interactive: contentWidth > width
        clip: interactive
        boundsBehavior: Flickable.DragOverBounds
        boundsMovement: Flickable.StopAtBounds
        contentItem.transform: Stretch {
            view: middle
        }

        Glide {
            id: glide

            view: middle
        }

        onWidthChanged: root.follow()
        onContentWidthChanged: root.follow()

        Behavior on contentX {
            enabled: !middle.dragging && !middle.moving && !glide.running

            NumberAnimation {
                duration: Tokens.durationSlow
                easing.type: Easing.OutCubic
            }
        }

        Row {
            id: pages

            spacing: root.upright ? 0 : root.metrics.space1
        }
    }

    Row {
        id: end

        anchors.right: root.upright ? parent.right : clock.left
        anchors.rightMargin: root.upright ? root.metrics.marginX : root.metrics.space3
        anchors.verticalCenter: start.verticalCenter
    }

    UiText {
        id: clock

        property date now: new Date()

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        anchors.verticalCenter: start.verticalCenter
        // A phone shows it itself.
        visible: !root.upright
        text: now.toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
        metrics: root.metrics
        font.pixelSize: root.metrics.clockSize

        Timer {
            interval: 1000
            repeat: true
            running: clock.visible
            triggeredOnStart: true
            onTriggered: clock.now = new Date()
        }
    }
}
