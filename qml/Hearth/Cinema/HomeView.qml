import QtQuick
import Hearth.Design
import Hearth.Cinema

// A page of the menu: the title that has the focus, and the rows at the
// bottom.
Item {
    id: root

    required property Browser browser
    // As Browser.titleAt() describes it.
    required property var title
    required property Metrics metrics

    TitleInfo {
        x: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 476 * root.metrics.unit
        width: 900 * root.metrics.unit
        title: root.title
        metrics: root.metrics
    }

    // Each page has rows of its own, which do not move from those of another.
    Repeater {
        model: [root.browser.page]

        Rows {
            anchors.left: root.left
            anchors.right: root.right
            anchors.bottom: root.bottom
            height: 456 * root.metrics.unit
            browser: root.browser
            metrics: root.metrics
            focused: root.browser.menu < 0
        }
    }

    Menu {
        anchors.fill: parent
        browser: root.browser
        metrics: root.metrics
    }
}
