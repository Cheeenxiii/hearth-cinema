import QtQuick
import Hearth.Design

// The menu at the top of a home: the settings on the left, the search and the
// pages in the middle, and the time.
Item {
    id: root

    required property Metrics metrics
    // Made of MenuEntry, as the two others.
    default property alias pages: pages.data
    property alias start: start.data
    // Before the time.
    property alias end: end.data

    readonly property Item focusedPage: Array.from(pages.children).find(entry => entry.focused === true) ?? null

    y: 34 * metrics.unit
    implicitHeight: 60 * metrics.unit

    // The pages slide to have it in the middle when there are too many of them.
    function follow(): void {
        if (focusedPage === null)
            return;
        const wanted = focusedPage.x + (focusedPage.width - middle.width) / 2;
        middle.contentX = Math.max(0, Math.min(wanted, middle.contentWidth - middle.width));
    }

    onFocusedPageChanged: follow()

    Item {
        id: start

        x: root.metrics.marginX
        width: childrenRect.width
        height: parent.height
    }

    Flickable {
        id: middle

        readonly property real from: start.x + start.width + root.metrics.space3
        readonly property real to: end.x - root.metrics.space3

        x: Math.max(from, Math.min((root.width - width) / 2, to - width))
        width: Math.min(contentWidth, to - from)
        height: parent.height
        contentWidth: pages.width
        interactive: contentWidth > width
        clip: interactive
        boundsBehavior: Flickable.StopAtBounds

        onWidthChanged: root.follow()
        onContentWidthChanged: root.follow()

        Behavior on contentX {
            enabled: !middle.moving

            NumberAnimation {
                duration: Tokens.durationSlow
                easing.type: Easing.OutCubic
            }
        }

        Row {
            id: pages

            spacing: root.metrics.space1
        }
    }

    Row {
        id: end

        anchors.right: clock.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
    }

    UiText {
        id: clock

        property date now: new Date()

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        anchors.verticalCenter: parent.verticalCenter
        text: now.toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
        metrics: root.metrics
        font.pixelSize: root.metrics.clockSize

        Timer {
            interval: 1000
            repeat: true
            running: root.visible
            triggeredOnStart: true
            onTriggered: clock.now = new Date()
        }
    }
}
