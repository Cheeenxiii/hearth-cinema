pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// A page of titles: the one that has the focus, and the rows at the bottom.
Fading {
    id: root

    required property Browser browser
    // As Browser.titleAt() describes it.
    required property var title
    required property Metrics metrics

    Passage {
        x: root.metrics.marginX
        y: root.metrics.unit * 124
        width: 900 * root.metrics.unit
        height: 480 * root.metrics.unit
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
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 456 * root.metrics.unit
        showing: root.browser.edition > 0 && root.browser.gridColumns() === 0 && root.browser.page !== Browse.Settings && root.browser.page !== Browse.Tv ? String(root.browser.page) : ""

        Scene {
            Rows {
                anchors.fill: parent
                browser: root.browser
                metrics: root.metrics
                focused: root.browser.menu < 0
            }
        }
    }
}
