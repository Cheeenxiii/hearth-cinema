pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// The chapters of a novel, and the page of each.
Appearing {
    id: root

    required property Reader reader
    required property WindowMetrics metrics

    readonly property var view: reader.reading

    onShownChanged: {
        if (shown)
            list.positionViewAtIndex(view.control, ListView.Center);
    }

    Bleed {
        OverPages {
            anchors.fill: parent
            color: Tokens.bgBase
        }
    }

    Header {
        id: header

        reader: root.reader
        metrics: root.metrics
        title: qsTr("Contents")
    }

    ListView {
        id: list

        anchors.top: parent.top
        anchors.topMargin: root.metrics.contentTop
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.metrics.upright ? root.width - 2 * root.metrics.lineX : Math.min(1100 * root.metrics.unit, root.width - 2 * root.metrics.marginX)
        bottomMargin: hints.height
        clip: true
        model: root.shown ? root.view.entries ?? 0 : 0
        currentIndex: root.view.over === "contents" ? root.view.control : -1
        highlightMoveDuration: Motion.reduced ? 0 : Tokens.durationBase
        preferredHighlightBegin: height * 0.3
        preferredHighlightEnd: height * 0.6
        highlightRangeMode: Touch.used ? ListView.NoHighlightRange : ListView.ApplyRange
        boundsBehavior: Flickable.DragOverBounds
        boundsMovement: Flickable.StopAtBounds
        contentItem.transform: Stretch {
            view: list
        }

        Glide {
            view: list
        }

        delegate: RowFrame {
            id: row

            required property int index

            readonly property var entry: {
                root.view;
                return root.reader.entryAt(index);
            }
            // A finger sees where it is by the light behind it.
            readonly property bool current: ListView.isCurrentItem

            width: ListView.view.width
            height: Math.max(implicitHeight, root.metrics.leastTouch)
            metrics: root.metrics
            focused: current && !Touch.used
            selected: current

            Tap {
                onTapped: root.reader.choose(0, row.index)
            }

            UiText {
                x: root.metrics.rowPadding + (row.entry.deep ?? 0) * root.metrics.space5
                anchors.verticalCenter: parent.verticalCenter
                width: page.x - x - root.metrics.space4
                elide: Text.ElideRight
                metrics: root.metrics
                text: row.entry.title ?? ""
            }

            UiText {
                id: page

                anchors.right: parent.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.verticalCenter: parent.verticalCenter
                metrics: root.metrics
                color: Tokens.textTertiary
                text: row.entry.page === undefined ? "" : Words.number(row.entry.page)
            }
        }
    }

    Hints {
        id: hints

        reader: root.reader
        metrics: root.metrics
        hints: [
            {
                button: HintBar.Back,
                label: qsTr("Close")
            },
            {
                button: HintBar.Accept,
                label: qsTr("Read")
            }
        ]
    }
}
