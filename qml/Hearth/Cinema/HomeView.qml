pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// A page of titles: the one that has the focus, and the rows at the bottom. In
// an upright window, the rows push it out of the way.
Fading {
    id: root

    required property Browser browser
    // As Browser.titleAt() describes it.
    required property var title
    required property WindowMetrics metrics
    // What the menu takes at the bottom.
    required property real footHeight

    // Of an upright window: the room for the title, and how much of it has gone.
    readonly property real headHeight: Math.min(0.5 * height, 900 * metrics.unit)
    readonly property real scrolled: scroller === null ? 0 : scroller.contentY - scroller.originY
    // What scrolls there.
    property Flickable scroller: null

    Passage {
        x: root.metrics.marginX
        y: root.metrics.unit * 124
        width: 900 * root.metrics.unit
        height: 480 * root.metrics.unit
        visible: !root.metrics.upright
        showing: root.title.id ?? ""

        Scene {
            ready: info.ready

            TitleInfo {
                id: info

                anchors.bottom: parent.bottom
                width: parent.width
                title: root.title
                metrics: root.metrics
            }
        }
    }

    // Each page has rows of its own.
    Passage {
        id: rows

        // What scrolls goes on under the bar of the system.
        anchors.left: parent.left
        anchors.leftMargin: -SafeArea.left
        anchors.right: parent.right
        anchors.rightMargin: -SafeArea.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.footHeight
        height: root.metrics.upright ? parent.height - root.footHeight + SafeArea.top : 456 * root.metrics.unit
        showing: root.browser.edition > 0 && root.browser.gridColumns() === 0 && root.browser.page !== Browse.Settings && root.browser.page !== Browse.Tv ? String(root.browser.page) : ""

        Scene {
            id: page

            Rows {
                id: lines

                anchors.fill: parent
                anchors.leftMargin: SafeArea.left
                anchors.topMargin: root.metrics.upright ? SafeArea.top : 0
                anchors.rightMargin: SafeArea.right
                browser: root.browser
                metrics: root.metrics
                focused: root.browser.menu < 0
                header: root.metrics.upright ? head : null
                headHeight: root.metrics.upright ? root.headHeight : 0
            }

            Binding {
                target: root
                property: "scroller"
                value: root.metrics.upright ? lines : null
                when: page.current
            }
        }
    }

    Component {
        id: head

        Item {
            id: top

            // Of the place that has the focus.
            readonly property var feature: root.browser.edition > 0 ? (root.browser.row, root.browser.column, root.browser.feature()) : ({})

            width: root.width
            height: root.headHeight

            Column {
                x: root.metrics.marginX
                anchors.bottom: parent.bottom
                anchors.bottomMargin: root.metrics.space5
                width: parent.width - 2 * x
                spacing: root.metrics.space4

                TitleInfo {
                    width: parent.width
                    title: top.feature
                    metrics: root.metrics
                    brief: true
                }

                ActionPill {
                    // What has the focus says it to a controller.
                    visible: Touch.used
                    width: Math.min(900 * root.metrics.unit, parent.width)
                    centered: true
                    icon: Icons.path("play")
                    label: top.feature.playable ? WatchWords.action(top.feature) : qsTr("Open")
                    focused: false
                    primary: true
                    metrics: root.metrics
                    onTapped: root.browser.touch(Browse.Feature, 0, 0)
                }
            }
        }
    }
}
