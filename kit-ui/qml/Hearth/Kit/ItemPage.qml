pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The page of a title: its picture, what it is, what can be done with it, and what
// it holds in lines below. All of it scrolls, but for the picture of a window that
// lies down.
Item {
    id: root

    required property WindowMetrics metrics
    // What the page is about, in words: its `name`, or the address of its `logo`; in
    // one line, the `facts`; a `lead`, a `summary` and the `credits`; how far one is,
    // from 0 to 1, as its `progress`, and what is `left`; what is in the way, as its
    // `trouble`. The addresses of its `backdrop`, or else of its `covers`, as
    // CoverPicture has them.
    required property var item
    // Those of ActionStack.
    required property list<var> actions
    // The action that has the focus, or gets it back.
    required property int action
    // The focus is on the actions, and not on what the title holds.
    required property bool onActions
    // How many things it holds, and which of them has the focus, or gets it back.
    required property int entries
    required property int place
    // One of these things.
    required property Component delegate
    // Of KitIcons, in place of a cover.
    property string icon
    // How high a cover is for its width, where the picture does not tell.
    property real coverShape: 1
    // That of CardGrid.
    property alias lineHeight: grid.lineHeight
    // Something else is over the page, or it does not know yet what it is about.
    property bool covered: false
    property bool waiting: false
    // What stands over the page at the bottom.
    property real footHeight: 0
    // Before, its picture does not fade in.
    property bool seen: false

    readonly property Flickable scroller: grid
    readonly property bool ready: !waiting && (grid.headerItem as Head).ready && backdrop.ready
    readonly property bool hasCover: item.covers !== undefined
    // The picture stays where it is, and what the title holds comes over it.
    readonly property bool isStill: !hasCover && !metrics.upright
    // Where what it holds comes to on such a page, from the bottom.
    readonly property real risen: 456 * metrics.unit
    readonly property real above: metrics.upright ? SafeArea.top : 0
    // What it holds goes under the way back.
    readonly property bool behind: !isStill
    // It stays where the actions are seen while what it holds comes, and else goes by
    // itself.
    property bool stays: false
    // How far down that is, from its top.
    property real seenAt: 0
    readonly property real hidden: isStill ? 0 : Math.max(0, (grid.headerItem as Head).actionsEnd + metrics.space4 - grid.preferredHighlightEnd)

    // An action was chosen.
    signal chosen(int index)
    // How many things a line has now.
    signal arranged(int columns)

    function stay() {
        if (stays && !grid.goes)
            grid.contentY = grid.originY + seenAt;
    }

    // Brings what has the focus in sight. A finger leaves the page where it is.
    function reveal() {
        stays = onActions;
        if (!stays)
            return;
        if (Touch.used) {
            seenAt = grid.contentY - grid.originY;
            return;
        }
        seenAt = hidden;
        grid.go(grid.originY + seenAt);
    }

    onOnActionsChanged: reveal()
    onHiddenChanged: {
        if (Touch.used)
            return;
        seenAt = hidden;
        Qt.callLater(stay);
    }

    Connections {
        target: Touch

        // A finger may have left the actions out of sight.
        function onUsedChanged() {
            if (!Touch.used)
                root.reveal();
        }
    }

    // It opens at its top, and does not go there.
    Component.onCompleted: {
        stays = onActions;
        stay();
    }

    Bleed {
        Backdrop {
            id: backdrop

            anchors.fill: parent
            address: root.item.backdrop ?? root.item.covers?.[0] ?? ""
            soft: root.hasCover
            metrics: root.metrics
            page: root.metrics.upright ? grid : null
            seen: root.seen
        }
    }

    CardGrid {
        id: grid

        anchors.fill: parent
        anchors.topMargin: -root.above
        anchors.bottomMargin: -SafeArea.bottom
        metrics: root.metrics
        entries: root.entries
        place: root.place
        coverShape: root.coverShape
        away: root.onActions
        delegate: root.delegate
        topMargin: 0
        bottomMargin: root.isStill ? Math.max(0, root.risen - cellHeight) : Math.max(root.footHeight, usualFoot)
        // Out of the shade.
        preferredHighlightBegin: {
            if (root.isStill)
                return height - root.risen;
            return root.metrics.upright ? 150 * root.metrics.unit + root.above : root.metrics.space4;
        }
        onArranged: columns => root.arranged(columns)
        // The grid moves when what it holds comes, or when what tells about the title
        // grows.
        onMovementStarted: root.stays = false
        onGoesChanged: Qt.callLater(root.stay)
        onCountChanged: Qt.callLater(root.stay)
        onOriginYChanged: Qt.callLater(root.stay)

        header: Head {}
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.waiting
    }

    component Head: Item {
        id: head

        readonly property bool ready: info.ready && cover.status !== Image.Loading
        readonly property real actionsEnd: words.y + stack.y + stack.height
        readonly property real end: words.y + words.height + (root.metrics.upright ? root.metrics.space5 : root.metrics.space6)

        // The grid starts after the margin.
        width: root.width - 2 * root.metrics.marginX
        height: {
            // What it holds is seen at the bottom.
            if (root.isStill)
                return Math.max(root.height - 256 * root.metrics.unit, end);
            return root.hasCover ? Math.max(end, cover.y + cover.height + root.metrics.space6) : end;
        }
        opacity: root.isStill && !root.onActions && !Touch.used ? 0.25 : 1

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        CoverPicture {
            id: cover

            // A picture that is much higher than a cover is cut.
            readonly property real drawn: Math.min(shape || root.coverShape, 1.6)
            readonly property real widest: (root.metrics.upright ? 620 : 360) * root.metrics.unit
            readonly property real highest: (root.metrics.upright ? 710 : 426) * root.metrics.unit

            x: root.metrics.upright ? (parent.width - width) / 2 : 0
            y: (root.metrics.upright ? 156 : 132) * root.metrics.unit + root.above
            width: Math.min(widest, highest / drawn)
            height: width * drawn
            // The same picture once its shape is known.
            pictureWidth: widest
            visible: root.hasCover
            metrics: root.metrics
            radius: root.metrics.radiusLarge
            covers: root.item.covers ?? []
            icon: root.icon
        }

        Column {
            id: words

            // Beside the cover, or under it, or over the backdrop.
            x: root.hasCover && !root.metrics.upright ? cover.width + root.metrics.space6 : 0
            y: {
                if (!root.hasCover)
                    return root.metrics.upright ? root.above + Math.min(0.36 * root.height, 640 * root.metrics.unit) : 90 * root.metrics.unit;
                return root.metrics.upright ? cover.y + cover.height + root.metrics.space5 : cover.y;
            }
            width: Math.min((root.hasCover ? 1200 : 900) * root.metrics.unit, parent.width - x)
            spacing: 18 * root.metrics.unit

            ItemInfo {
                id: info

                width: parent.width
                item: root.item
                metrics: root.metrics
                // What it is about comes after what can be done with it.
                brief: root.metrics.upright
            }

            Row {
                visible: root.item.progress > 0
                spacing: root.metrics.iconGap

                ProgressLine {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 320 * root.metrics.unit
                    height: root.metrics.space2
                    radius: height / 2
                    progress: root.item.progress ?? 0
                }

                Aside {
                    text: root.item.left ?? ""
                }
            }

            ActionStack {
                id: stack

                // The names of the buttons may go past the text.
                width: head.width - words.x
                visible: root.actions.length > 0
                metrics: root.metrics
                actions: root.actions
                focusIndex: root.onActions && !root.covered && !Touch.used ? root.action : -1
                onChosen: index => root.chosen(index)
            }

            Aside {
                width: parent.width
                visible: text !== ""
                wrapMode: Text.Wrap
                text: root.item.trouble ?? ""
            }

            ItemAbout {
                visible: root.metrics.upright
                width: parent.width
                item: root.item
                metrics: root.metrics
            }
        }
    }

    component Aside: UiText {
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Caption
    }
}
