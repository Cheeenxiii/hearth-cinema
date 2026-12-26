pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The titles, a page at a time, over the picture of the one it is about.
Item {
    id: root

    required property Browser browser
    // As in Player.
    required property int buttonLabels
    required property bool confirmsRight

    readonly property WindowMetrics metrics: WindowMetrics {
        viewWidth: root.width
        viewHeight: root.height
    }
    // What is said of the server, above the menu of an upright window.
    readonly property real noticeRoom: metrics.upright && notice.visible ? notice.height : 0
    // Where the list of a page of the menu starts: under what is said of the server
    // when that is on top.
    readonly property real listTop: browser.offline && !browser.failed && !metrics.upright ? (116 * metrics.unit) + notice.height + metrics.space4 : 130 * metrics.unit
    // What the menu, that and the hints take at the bottom of an upright window.
    readonly property real footHeight: metrics.upright ? menu.footHeight + noticeRoom + hints.room : 0
    readonly property bool inMenu: browser.menu >= 0
    readonly property bool inSettings: browser.page === Browse.Settings
    readonly property bool inSearch: browser.page === Browse.Search
    readonly property bool inTv: browser.page === Browse.Tv
    readonly property bool inList: browser.page === Browse.MyList
    readonly property bool inDownloads: browser.page === Browse.Downloads
    // The episodes of a series are over the downloads.
    readonly property bool inCopies: browser.copiedSeries !== ""
    // The page of the menu has a content of its own, without rows.
    readonly property bool inOther: inSettings || inSearch || inTv || inList || inDownloads
    readonly property bool empty: browser.edition > 0 && browser.downloadsEdition >= 0 && browser.isEmpty()
    // The seasons and the episodes of a series.
    readonly property bool listing: browser.depth > 0 && (browser.part === Browse.Seasons || browser.part === Browse.Episodes)
    // Something is over the page of the menu, which then stays as it was left.
    readonly property bool covered: browser.depth > 0 || browser.listing || inCopies
    // The one whose page is opened.
    readonly property var title: browser.edition > 0 && browser.depth > 0 ? browser.openedTitle() : ({})
    // The one that the page of the menu is about. A finger, which goes anywhere,
    // does not change it.
    readonly property var feature: {
        if (browser.edition === 0 || inOther)
            return {};
        return metrics.upright && Touch.used ? browser.feature() : browser.titleAt(browser.row, browser.column);
    }

    // What has the focus in the guide of the television.
    readonly property var programme: browser.edition > 0 && inTv ? browser.programmeAt(browser.channel, browser.programme) : ({})

    function acceptOfTitle(): string {
        switch (browser.part) {
        case Browse.Alike:
            return qsTr("Open");
        case Browse.Episodes:
            return browser.aim === Browse.Episode ? qsTr("Watch") : qsTr("Choose");
        default:
            return browser.actionCount() > 0 ? qsTr("Choose") : "";
        }
    }

    function acceptOfCopy(): string {
        if (browser.copyOnAction)
            return qsTr("Choose");
        const copy = browser.edition + browser.downloadsEdition >= 0 ? browser.copyAt(browser.copiedSeries, browser.copyPlace) : {};
        if (copy.series !== undefined)
            return qsTr("Open");
        return copy.state === Browse.Downloaded ? qsTr("Watch") : "";
    }

    FrameAnimation {
        running: root.browser.ticking
        onTriggered: root.browser.tick()
    }

    // The directions follow what is beside what.
    Binding {
        target: root.browser
        property: "upright"
        value: root.metrics.upright
    }

    Connections {
        target: root.browser

        function onConfirmed() {
            Motion.pressed();
        }
    }

    // The server may be back, or have something new.
    Timer {
        interval: (root.browser.offline ? 10 : 600) * 1000
        repeat: true
        running: !root.browser.playing
        onTriggered: root.browser.refresh()
    }

    Timer {
        interval: 20 * 1000
        repeat: true
        // What a channel shows is told over it too.
        running: root.inTv
        triggeredOnStart: true
        onTriggered: root.browser.passTime()
    }

    Navigation {
        id: pages

        anchors.fill: parent
        metrics: root.metrics
        above: {
            if (root.browser.failed)
                return "";
            if (root.browser.depth > 0)
                // The episodes are over the page of their series.
                return root.listing ? `episodes ${2 * root.browser.depth + 1}` : `title ${2 * root.browser.depth}`;
            if (root.inCopies)
                return "copies 1";
            return root.browser.listing ? "values" : "";
        }
        kinds: ({
                title: titlePage,
                episodes: episodes,
                values: values,
                copies: copies
            })
        onBackChosen: root.browser.touchBack()

        Bleed {
            Backdrop {
                anchors.fill: parent
                visible: !root.metrics.upright
                address: root.metrics.upright ? "" : root.feature.backdrop ?? root.programme.picture ?? ""
                metrics: root.metrics
                rows: true
                opacity: root.inSettings || root.inSearch || root.inList || root.inDownloads ? 0 : 1

                CrossFade on opacity {}
            }
        }

        HomeView {
            id: home

            anchors.fill: parent
            footHeight: root.footHeight
            shown: !root.inOther && !root.browser.failed
            browser: root.browser
            title: root.feature
            metrics: root.metrics
        }

        OtherPage {
            page: Browse.Settings
            content: SettingsView {
                footHeight: menu.footHeight + root.noticeRoom + hints.room
                browser: root.browser
                metrics: root.metrics
            }
        }

        OtherPage {
            page: Browse.Search
            content: SearchView {
                footHeight: root.footHeight
                browser: root.browser
                metrics: root.metrics
            }
        }

        OtherPage {
            page: Browse.MyList
            content: Item {
                PosterGrid {
                    x: root.metrics.marginX - ringRoom
                    y: root.listTop
                    page: Browse.MyList
                    room: parent.width - 2 * x
                    height: parent.height - y - root.footHeight
                    browser: root.browser
                    metrics: root.metrics
                    focused: !root.inMenu
                }
            }
        }

        OtherPage {
            page: Browse.Downloads
            content: Item {
                DownloadsView {
                    anchors.fill: parent
                    anchors.topMargin: root.listTop
                    anchors.bottomMargin: root.footHeight
                    clip: true
                    browser: root.browser
                    series: ""
                    metrics: root.metrics
                    focused: !root.inMenu
                }
            }
        }

        OtherPage {
            page: Browse.Tv
            content: GuideView {
                browser: root.browser
                programme: root.programme
                footHeight: root.footHeight
                metrics: root.metrics
            }
        }

        Fading {
            // The menu goes on under the bars of the system, and fades there too.
            anchors.fill: parent
            anchors.leftMargin: -SafeArea.left
            anchors.topMargin: -SafeArea.top
            anchors.rightMargin: -SafeArea.right
            anchors.bottomMargin: -SafeArea.bottom
            shown: !root.browser.failed

            HomeMenu {
                id: menu

                anchors.leftMargin: SafeArea.left
                anchors.topMargin: SafeArea.top
                anchors.rightMargin: SafeArea.right
                anchors.bottomMargin: SafeArea.bottom
                upright: root.metrics.upright
                browser: root.browser
                metrics: root.metrics
            }
        }
    }

    // A page of the menu without rows.
    component OtherPage: MenuPage {
        required property int page

        showing: root.browser.page === page && !root.browser.failed && !root.empty ? "open" : ""
    }

    Component {
        id: titlePage

        TitleView {
            footHeight: hints.room
            browser: root.browser
            title: root.title
            metrics: root.metrics
        }
    }

    Component {
        id: episodes

        EpisodesView {
            browser: root.browser
            title: root.title
            metrics: root.metrics
        }
    }

    Component {
        id: copies

        Item {
            readonly property alias scroller: list
            property string name

            DownloadsView {
                id: list

                anchors.fill: parent
                anchors.topMargin: 130 * root.metrics.unit
                anchors.bottomMargin: hints.room
                clip: true
                browser: root.browser
                series: ""
                metrics: root.metrics
                focused: true
            }

            // Kept while the page leaves.
            Component.onCompleted: {
                list.series = root.browser.copiedSeries;
                name = root.browser.copiedSeriesName();
            }
        }
    }

    Component {
        id: values

        SettingValues {
            footHeight: hints.room
            browser: root.browser
            metrics: root.metrics
        }
    }

    BackButton {
        id: back

        // The pages have their own.
        wanted: root.browser.failed
        metrics: root.metrics
        onChosen: root.browser.touchBack()
    }

    // The first time, nothing is on the disk yet.
    Waiting {
        anchors.centerIn: parent
        expected: root.browser.awaited && !root.browser.failed && !root.browser.linking && !root.inSettings
        metrics: root.metrics
    }

    component Message: UiText {
        width: Math.min(implicitWidth, root.width - 2 * root.metrics.marginX)
        wrapMode: Text.WordWrap
        metrics: root.metrics
        textStyle: UiText.Heading
    }

    Message {
        anchors.centerIn: parent
        horizontalAlignment: Text.AlignHCenter
        visible: root.browser.failed || root.empty && !root.browser.awaited && !root.covered
        text: {
            if (root.browser.failed)
                return qsTr("The film server isn't answering.");
            //: "My list" is a button of these pages.
            if (root.inList)
                return qsTr("Your list is empty. “My list” is on the page of each title.");
            return root.inDownloads ? qsTr("Nothing is downloaded yet. Films and episodes can be downloaded from their page.") : qsTr("There is nothing to watch here yet.");
        }
    }

    PillButton {
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height / 2 + root.metrics.space6
        width: 420 * root.metrics.unit
        visible: Touch.used && root.browser.failed
        focused: false
        text: qsTr("Try again")
        metrics: root.metrics

        Tap {
            onTapped: root.browser.tryAgain()
        }
    }

    // Above the menu of an upright window, or else beside what is on top.
    Rectangle {
        id: notice

        readonly property bool atFoot: root.metrics.upright
        // Beside the logo of a title page or what is looked for.
        readonly property bool atEnd: root.browser.depth > 0 || root.inSearch

        x: {
            if (atFoot)
                return 0;
            return atEnd ? root.width - width - root.metrics.marginX : root.metrics.marginX;
        }
        y: {
            if (atFoot)
                return root.height - menu.footHeight - height;
            if (root.browser.depth > 0)
                return 40 * root.metrics.unit;
            return (root.inSearch ? 146 : 116) * root.metrics.unit;
        }
        width: atFoot ? root.width : said.width
        height: said.height + (atFoot ? 2 * root.metrics.space3 : 0)
        visible: root.browser.offline && !root.browser.failed && !(root.covered && (atFoot || root.inCopies))
        color: atFoot ? Tokens.bgElevated : "transparent"

        Message {
            id: said

            anchors.verticalCenter: parent.verticalCenter
            x: notice.atFoot ? root.metrics.marginX : 0
            width: Math.min(implicitWidth, root.width - 2 * root.metrics.marginX - (Touch.used && root.covered ? back.width + root.metrics.space4 : 0))
            text: root.browser.away ? qsTr("The film server isn't answering. Here is what you can watch without it.") : qsTr("The film server isn't answering.")
            color: Tokens.textSecondary
            textStyle: UiText.Caption
        }
    }

    UpdateNotice {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX
        y: 146 * root.metrics.unit
        atHome: home.shown && !root.covered && root.browser.edition > 0 && !root.browser.playing && !root.browser.linking && !root.browser.asksForDrives
        metrics: root.metrics
    }

    RemovalDialog {
        browser: root.browser
        ofSeries: root.inDownloads ? root.inCopies : root.title.seasons !== undefined
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    QuitDialog {
        browser: root.browser
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    PlacesDialog {
        browser: root.browser
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    SeriesDownloadDialog {
        browser: root.browser
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    OptionsDialog {
        browser: root.browser
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    MarkingDialog {
        browser: root.browser
        metrics: root.metrics
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
    }

    Hints {
        id: hints

        footHeight: root.covered ? 0 : menu.footHeight + root.noticeRoom
        wanted: root.browser.removing === 0 && !root.browser.asksForSeries && root.browser.options < 0 && root.browser.marking === 0 && root.browser.places.length === 0 && !root.browser.asksForDrives && !Updates.open
        buttonLabels: root.buttonLabels
        confirmsRight: root.confirmsRight
        metrics: root.metrics
        options: root.browser.edition > 0 && root.browser.hasOptions ? qsTr("Options") : ""
        accept: {
            if (root.browser.failed)
                return qsTr("Try again");
            if (root.browser.edition === 0)
                return "";
            if (root.browser.depth > 0)
                return root.acceptOfTitle();
            if (!root.inMenu && root.inDownloads)
                return root.acceptOfCopy();
            if (!root.inMenu && (root.browser.listing || root.inSearch && root.browser.searchPart !== Browse.Found))
                return qsTr("Choose");
            if (!root.inMenu && root.inTv) {
                const later = root.programme.name !== undefined && root.programme.from > root.browser.guideNow;
                //: What has the focus is for later: the channel is watched as it is now.
                return later ? qsTr("Watch the channel") : qsTr("Watch");
            }
            return root.inMenu || root.inSettings ? qsTr("Choose") : qsTr("Open");
        }
        back: {
            const inFound = root.inSearch && !root.inMenu && root.browser.searchPart === Browse.Found;
            if (root.browser.depth > 0 || root.browser.listing || root.inCopies || root.metrics.upright && inFound)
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
