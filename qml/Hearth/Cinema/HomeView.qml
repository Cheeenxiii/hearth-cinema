import QtQuick
import Hearth.Design
import Hearth.Cinema

// The titles: the one that has the focus over the whole screen, and the rows
// at the bottom.
Item {
    id: root

    required property Browser browser

    readonly property Metrics metrics: Metrics {
        viewHeight: root.height
        uiScale: 1
    }
    readonly property bool inMenu: browser.menu >= 0
    readonly property bool empty: browser.edition > 0 && browser.rowCount() === 0
    readonly property var title: browser.edition > 0 ? browser.titleAt(browser.row, browser.column) : ({})

    FrameAnimation {
        running: root.browser.ticking
        onTriggered: root.browser.tick()
    }

    // The server may be back, or have something new.
    Timer {
        interval: (root.browser.offline ? 10 : 600) * 1000
        repeat: true
        running: !root.browser.playing
        onTriggered: root.browser.refresh()
    }

    Rectangle {
        anchors.fill: parent
        color: Tokens.bgBase
    }

    Backdrop {
        anchors.fill: parent
        address: root.title.backdrop ?? ""
        metrics: root.metrics
    }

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
            focused: !root.inMenu
        }
    }

    Menu {
        anchors.fill: parent
        visible: !root.browser.failed
        browser: root.browser
        metrics: root.metrics
    }

    component Message: Text {
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.headingSize
    }

    Message {
        anchors.centerIn: parent
        visible: root.browser.failed || root.empty
        text: root.browser.failed ? qsTr("The film server isn't answering.") : qsTr("There is nothing to watch here yet.")
    }

    Message {
        x: root.metrics.marginX
        y: 48 * root.metrics.unit
        visible: root.browser.offline && !root.browser.failed
        text: qsTr("The film server isn't answering.")
        color: Tokens.textSecondary
        font.pixelSize: root.metrics.captionSize
    }

    Hints {
        metrics: root.metrics
        accept: {
            if (root.browser.failed)
                return qsTr("Try again");
            if (root.browser.edition === 0)
                return "";
            if (!root.inMenu && root.browser.rowAt(root.browser.row).about === Browse.Started)
                //: Plays the film from where the viewer left it.
                return qsTr("Resume");
            return qsTr("Open");
        }
        back: {
            if (!root.browser.failed && !root.inMenu)
                //: Goes to the menu at the top of the screen.
                return qsTr("Menu");
            if (root.browser.failed || root.browser.page === Browse.Home)
                //: Closes the application.
                return qsTr("Quit");
            //: The first page.
            return qsTr("Home");
        }
    }
}
