pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The titles, a page at a time, over the picture of the one it is about.
Item {
    id: root

    required property Browser browser
    // Those of the controller, as Controller.ButtonLabels.
    required property int buttonLabels

    readonly property Metrics metrics: Metrics {
        viewHeight: root.height
        uiScale: 1
    }
    readonly property bool inMenu: browser.menu >= 0
    readonly property bool inSettings: browser.page === Browse.Settings
    readonly property bool empty: browser.edition > 0 && !inSettings && browser.rowCount() === 0
    // The seasons and the episodes of a series.
    readonly property bool listing: browser.depth > 0 && (browser.part === Browse.Seasons || browser.part === Browse.Episodes)
    // The one that has the focus, or whose page is opened.
    readonly property var title: {
        if (browser.edition === 0)
            return {};
        return browser.depth > 0 ? browser.openedTitle() : browser.titleAt(browser.row, browser.column);
    }

    function acceptOfTitle(): string {
        switch (browser.part) {
        case Browse.Alike:
            return qsTr("Open");
        case Browse.Episodes:
            return qsTr("Watch");
        default:
            return browser.actionCount() > 0 ? qsTr("Select") : "";
        }
    }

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
        rows: root.browser.depth === 0
        opacity: root.listing || root.inSettings ? 0 : 1

        CrossFade on opacity {}
    }

    HomeView {
        anchors.fill: parent
        visible: opacity > 0 && !root.browser.failed
        opacity: root.browser.depth === 0 && !root.inSettings ? 1 : 0
        browser: root.browser
        title: root.browser.edition > 0 ? root.browser.titleAt(root.browser.row, root.browser.column) : ({})
        metrics: root.metrics

        CrossFade on opacity {}
    }

    // Comes over a page of another kind, and leaves at once.
    component Page: Loader {
        anchors.fill: parent

        onLoaded: arrival.restart()

        OpacityAnimator on opacity {
            id: arrival

            from: 0
            to: 1
            duration: Tokens.durationSlow
            easing.type: Tokens.easingMove
        }
    }

    Page {
        active: root.browser.depth > 0 && !root.listing
        sourceComponent: TitleView {
            browser: root.browser
            title: root.title
            metrics: root.metrics
        }
    }

    Page {
        active: root.listing
        sourceComponent: EpisodesView {
            browser: root.browser
            title: root.title
            metrics: root.metrics
        }
    }

    Page {
        active: root.inSettings
        sourceComponent: SettingsView {
            browser: root.browser
            metrics: root.metrics
        }
    }

    Menu {
        anchors.fill: parent
        visible: opacity > 0 && !root.browser.failed
        opacity: root.browser.depth === 0 && !root.browser.listing ? 1 : 0
        browser: root.browser
        metrics: root.metrics

        CrossFade on opacity {}
    }

    component Message: UiText {
        metrics: root.metrics
        textStyle: UiText.Heading
    }

    Message {
        anchors.centerIn: parent
        visible: root.browser.failed || root.empty
        text: root.browser.failed ? qsTr("The film server isn't answering.") : qsTr("There is nothing to watch here yet.")
    }

    Message {
        // Beside the logo of a title page, or else under the menu.
        x: root.browser.depth > 0 ? root.width - width - root.metrics.marginX : root.metrics.marginX
        y: (root.browser.depth > 0 ? 40 : 116) * root.metrics.unit
        visible: root.browser.offline && !root.browser.failed
        text: qsTr("The film server isn't answering.")
        color: Tokens.textSecondary
        textStyle: UiText.Caption
    }

    Hints {
        buttonLabels: root.buttonLabels
        metrics: root.metrics
        accept: {
            if (root.browser.failed)
                return qsTr("Try again");
            if (root.browser.edition === 0)
                return "";
            if (root.browser.depth > 0)
                return root.acceptOfTitle();
            if (!root.inMenu && root.browser.listing)
                return qsTr("Select");
            if (!root.inMenu && root.browser.rowAt(root.browser.row).about === Browse.Started)
                //: Plays the film from where the viewer left it.
                return qsTr("Resume");
            return qsTr("Open");
        }
        back: {
            if (root.browser.depth > 0 || root.browser.listing)
                return qsTr("Back");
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
