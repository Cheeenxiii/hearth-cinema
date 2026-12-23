pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The rows of a page, the one that has the focus at the top.
ListView {
    id: root

    required property Browser browser
    required property Metrics metrics
    // Otherwise the menu has the focus.
    required property bool focused

    readonly property real rowHeight: 410 * metrics.unit

    function heading(row: var): string {
        switch (row.about) {
        case Browse.Started:
            //: Films and series that the viewer has not finished.
            return qsTr("Continue watching");
        case Browse.New:
            return qsTr("Recently added");
        case Browse.Like:
            //: %1 is the title of a film or a series.
            return qsTr("Because you watched %1").arg(row.subject);
        case Browse.Genre:
            return row.subject;
        case Browse.ShortFilms:
            //: Films that do not last long.
            return qsTr("For a short evening");
        case Browse.NeverWatched:
            return qsTr("Never watched");
        case Browse.WatchedLongAgo:
            //: Films and series that the viewer watched long ago.
            return qsTr("Watch again");
        case Browse.AllFilms:
            return qsTr("All films");
        case Browse.AllSeries:
            return qsTr("All series");
        default:
            return "";
        }
    }

    clip: true
    interactive: false
    model: browser.edition > 0 ? browser.rowCount() : 0
    currentIndex: browser.row
    // A new model sends the list back to its start.
    onModelChanged: currentIndex = Qt.binding(() => browser.row)
    highlightRangeMode: ListView.ApplyRange
    preferredHighlightBegin: 0
    preferredHighlightEnd: rowHeight
    highlightMoveDuration: Tokens.durationSlow
    highlightMoveVelocity: -1
    // The last row comes to the top too.
    footer: Item {
        width: 1
        height: root.height - root.rowHeight
    }

    delegate: Column {
        id: line

        required property int index

        readonly property bool current: index === root.browser.row
        readonly property var row: root.browser.edition > 0 ? root.browser.rowAt(index) : ({})
        readonly property int column: {
            if (current)
                return root.browser.column;
            return root.browser.edition > 0 ? root.browser.columnOf(index) : 0;
        }
        readonly property bool wide: row.about === Browse.Started

        width: root.width
        height: root.rowHeight
        opacity: current ? 1 : 0.45

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        Text {
            x: root.metrics.marginX
            width: parent.width - 2 * x
            topPadding: 12 * root.metrics.unit
            bottomPadding: 18 * root.metrics.unit
            text: root.heading(line.row)
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: Tokens.textPrimary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.labelSize
            lineHeightMode: Text.FixedHeight
            lineHeight: root.metrics.labelLine
        }

        ListView {
            id: cards

            readonly property real cardWidth: (line.wide ? 392 : 200) * root.metrics.unit

            width: parent.width
            height: (line.wide ? 220 : 284) * root.metrics.unit
            orientation: ListView.Horizontal
            interactive: false
            spacing: root.metrics.homeTileGap
            leftMargin: root.metrics.marginX
            rightMargin: root.metrics.marginX
            model: line.row.count ?? 0
            currentIndex: line.column
            onModelChanged: currentIndex = Qt.binding(() => line.column)
            // The title before the one that has the focus stays in sight.
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: root.metrics.marginX + cardWidth + spacing
            preferredHighlightEnd: width - root.metrics.marginX
            highlightMoveDuration: Tokens.durationSlow
            highlightMoveVelocity: -1

            delegate: Loader {
                id: card

                required property int index

                readonly property bool focused: root.focused && line.current && index === root.browser.column
                readonly property var title: root.browser.edition > 0 ? root.browser.titleAt(line.index, index) : ({})

                width: cards.cardWidth
                height: cards.height
                sourceComponent: line.wide ? started : poster

                Component {
                    id: poster

                    PosterCard {
                        title: card.title
                        focused: card.focused
                        metrics: root.metrics
                    }
                }

                Component {
                    id: started

                    StartedCard {
                        title: card.title
                        started: root.browser.edition > 0 ? root.browser.startedAt(card.index) : ({})
                        focused: card.focused
                        metrics: root.metrics
                    }
                }
            }
        }
    }
}
