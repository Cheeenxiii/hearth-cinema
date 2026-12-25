pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// What there is to read: the series that has the focus, and the rows below.
Item {
    id: root

    required property Reader reader
    required property Metrics metrics
    required property bool covered

    readonly property var view: reader.home
    readonly property var featured: reader.featured
    readonly property bool focused: !covered && !reader.touch
    readonly property real cardWidth: 184 * metrics.unit
    readonly property real rowsTop: 520 * metrics.unit

    function heading(row: var): string {
        switch (row.about) {
        case "started":
            //: Comics that the reader has not finished.
            return qsTr("Continue reading");
        case "drives":
            return Words.onDrives();
        case "copies":
            //: Comics of a server that can be read without it.
            return qsTr("Downloaded");
        case "new":
            //: The last comics of a library of the server. %1 is its name.
            return qsTr("Recently added: %1").arg(row.name);
        case "category":
            return row.name;
        default:
            return "";
        }
    }

    // What it tells about changes with the focus, but not each time that the view
    // is described again.
    readonly property string featuredKey: featured.key ?? ""
    readonly property string featuredCover: featured.cover ?? ""
    readonly property string rested: `${view.waiting} ${featuredKey} ${featuredCover}`

    onRestedChanged: resting.restart()

    Timer {
        id: resting

        interval: Tokens.durationSlow
        running: true
        onTriggered: {
            backdrop.address = root.featuredCover;
            root.reader.rest();
        }
    }

    Backdrop {
        id: backdrop

        anchors.fill: parent
        metrics: root.metrics
        darkFrom: root.rowsTop + root.metrics.space7
        textWidth: told.x + told.width
    }

    HomeTop {
        id: top

        width: parent.width
        y: root.metrics.marginTop
        reader: root.reader
        metrics: root.metrics
        focused: root.focused && root.view.row < 0
    }

    FeaturedInfo {
        id: told

        x: root.metrics.marginX
        anchors.top: top.bottom
        anchors.topMargin: root.metrics.space4
        anchors.bottom: rows.top
        anchors.bottomMargin: root.metrics.space3
        width: Math.min(1100 * root.metrics.unit, root.width - 2 * root.metrics.marginX)
        featured: root.featured
        metrics: root.metrics
    }

    Waiting {
        anchors.centerIn: parent
        metrics: root.metrics
        expected: root.view.waiting && root.view.count === 0
    }

    FocusList {
        id: rows

        anchors.fill: parent
        anchors.topMargin: root.rowsTop
        clip: true
        spacing: root.metrics.space4
        bottomMargin: root.metrics.space7 + root.metrics.space6
        entries: root.view.count
        place: Math.max(0, root.view.row)
        interactive: true
        preferredHighlightBegin: 0
        preferredHighlightEnd: Math.min(height, 400 * root.metrics.unit)
        // A finger leaves no row cut at the top.
        snapMode: ListView.SnapToItem

        delegate: Loader {
            id: line

            required property int index

            readonly property var row: root.reader.edition, root.view, root.reader.homeRowAt(index)
            readonly property bool current: root.focused && index === root.view.row

            width: rows.width
            sourceComponent: row.about === "notice" ? notice : cards

            Component {
                id: notice

                NoticeRow {
                    metrics: root.metrics
                    notice: line.row.notice ?? ""
                    focused: line.current
                    onChosen: root.reader.choose(line.index + 1, 0)
                }
            }

            Component {
                id: cards

                Column {
                    RowHeading {
                        width: line.width
                        metrics: root.metrics
                        text: root.heading(line.row)
                    }

                    CardRow {
                        width: line.width
                        height: root.cardWidth * 1.42 + root.metrics.space3 + 2 * root.metrics.captionLine
                        cardWidth: root.cardWidth
                        metrics: root.metrics
                        entries: line.row.count ?? 0
                        place: line.row.column ?? 0
                        interactive: true

                        delegate: CoverCard {
                            required property int index

                            readonly property bool started: line.row.about === "started"

                            width: root.cardWidth
                            metrics: root.metrics
                            card: root.reader.edition, root.reader.homeCardAt(line.index, index)
                            focused: line.current && index === line.row.column
                            title: {
                                if (card.more)
                                    //: The last card of a row, which opens all the others.
                                    return qsTr("See all");
                                return (started ? card.series : card.title) ?? "";
                            }
                            subtitle: started ? Words.shortly(card.name) : ""
                            onChosen: root.reader.choose(line.index + 1, index)
                        }
                    }
                }
            }
        }
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        hints: [
            {
                button: HintBar.Back,
                label: qsTr("Quit")
            },
            {
                button: HintBar.Accept,
                label: qsTr("Open")
            }
        ]
    }
}
