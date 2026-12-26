pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The page of a film or of a series: what it is, what can be done with it, and
// the titles like it at the bottom.
ItemPage {
    id: root

    required property Browser browser
    // As Browser.openedTitle() describes it.
    required property var title

    readonly property bool inAlike: browser.part === Browse.Alike
    readonly property real alikeWidth: metrics.rowCardWidth((metrics.upright ? 250 : 200) * metrics.unit)
    readonly property int alikeCount: browser.edition > 0 ? browser.alikeCount() : 0

    readonly property var download: browser.edition > 0 && browser.downloadsEdition >= 0 ? browser.titleDownload() : ({})

    // Its words are too long for a round button.
    readonly property bool downloadTrouble: [Browse.NoRoom, Browse.Gone].includes(download.state)

    readonly property bool watched: browser.edition > 0 && title.id !== undefined && browser.isWatched(title.id)

    readonly property int actionCount: browser.edition > 0 ? browser.actionCount() : 0

    function actionAt(index: int): int {
        return browser.edition > 0 ? browser.actionAt(index) : 0;
    }

    // One or two words, but for the main one.
    function labelOf(action: int, main: bool): string {
        switch (action) {
        case Browse.Download:
            if (download.state === Browse.Downloaded)
                return qsTr("Downloaded");
            if (downloadTrouble)
                return qsTr("Cancel");
            //: Copies a film or an episode, to watch it without the server.
            return DownloadWords.progress(download) || qsTr("Download");
        case Browse.ListEpisodes:
            return qsTr("Episodes");
        case Browse.Watched:
            if (watched)
                //: The viewer has seen this film or all of this series.
                return qsTr("Watched");
            //: Says that the viewer has seen this film or this series. Under a round button.
            return qsTr("Mark watched");
        case Browse.List:
            if (main)
                //: The list where the viewer puts what they want to watch.
                return title.listed ? qsTr("In my list") : qsTr("Add to my list");
            //: The name of the list where the viewer puts what they want to watch.
            return qsTr("My list");
        case Browse.Restart:
            //: Plays the film, or the episode, again from its beginning.
            return qsTr("Restart");
        default:
            return WatchWords.action(title);
        }
    }

    function iconOf(action: int): string {
        switch (action) {
        case Browse.Download:
            // The name under it tells the state, rather than what it does.
            return download.state === Browse.Downloaded ? Icons.path("check") : DownloadWords.icon(download.state);
        case Browse.ListEpisodes:
            return KitIcons.path("cards-three");
        case Browse.List:
            return Icons.path(title.listed ? "check" : "plus");
        case Browse.Watched:
            return Icons.path(watched ? "check" : "eye");
        case Browse.Restart:
            return KitIcons.path("arrow-counter-clockwise");
        default:
            return Icons.path("play");
        }
    }

    // Why there is nothing to watch, or what is wrong with the download.
    function trouble(): string {
        if (downloadTrouble)
            return DownloadWords.progress(download);
        if (browser.episodesRead === Browse.Pending || browser.offline || actionAt(0) !== Browse.List)
            return "";
        return browser.episodesRead === Browse.Failed ? qsTr("The episodes can't be read right now.") : qsTr("There is no episode to watch yet.");
    }

    item: Object.assign(TitleWords.item(title), {
        trouble: trouble()
    })
    actions: Array.from({
        length: actionCount
    }, (_, index) => {
        const action = actionAt(index);
        return {
            icon: iconOf(action),
            label: labelOf(action, index === 0)
        };
    })
    action: browser.action
    onActions: browser.part === Browse.Actions
    // One line of cards.
    entries: alikeCount > 0 ? 1 : 0
    place: 0
    lineHeight: heading.implicitHeight + 1.42 * alikeWidth + metrics.space3
    onChosen: index => browser.touch(Browse.ActionButton, 0, index)

    // Only to know its height.
    RowHeading {
        id: heading

        visible: false
        text: qsTr("More like this")
        metrics: root.metrics
    }

    delegate: Item {
        width: GridView.view.cellWidth
        height: GridView.view.cellHeight

        Column {
            id: alike

            // From one side of the screen to the other.
            x: -root.metrics.marginX
            width: root.width
            // Room for the ring around a poster.
            bottomPadding: root.metrics.space3
            opacity: root.inAlike || Touch.used ? 1 : 0.7
            layer.enabled: !Touch.used && !root.metrics.upright
            layer.effect: MultiEffect {
                maskEnabled: true
                maskSource: fade
                maskThresholdMin: 0.5
                maskSpreadAtMin: 1
            }

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }

            RowHeading {
                width: parent.width
                text: heading.text
                metrics: root.metrics
            }

            CardRow {
                id: cards

                width: parent.width
                height: 1.42 * cardWidth
                cardWidth: root.alikeWidth
                metrics: root.metrics
                entries: root.alikeCount
                place: root.browser.alike

                delegate: PosterCard {
                    id: card

                    required property int index

                    width: cards.cardWidth
                    height: cards.height
                    title: root.browser.edition > 0 ? root.browser.alikeAt(index) : ({})
                    focused: root.inAlike && root.browser.alike === index
                    pressed: tap.pressed
                    metrics: root.metrics

                    Tap {
                        id: tap

                        onTapped: root.browser.touch(Browse.AlikeCard, 0, card.index)
                        onLongPressed: root.browser.hold(Browse.AlikeCard, 0, card.index)
                    }
                }
            }
        }

        // The hints are over the titles like it until these have the focus, but for
        // those of an upright window.
        Rectangle {
            id: fade

            anchors.fill: alike
            visible: false
            layer.enabled: true
            gradient: Gradient {
                orientation: Gradient.Horizontal

                GradientStop {
                    position: 0.55
                    color: "white"
                }
                GradientStop {
                    position: 0.72
                    color: Qt.rgba(1, 1, 1, root.inAlike ? 1 : 0)

                    Behavior on color {
                        ColorAnimation {
                            duration: Tokens.durationBase
                        }
                    }
                }
            }
        }
    }
}
