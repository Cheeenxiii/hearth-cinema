pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// What there is to read: the series that has the focus, and the rows below, which
// push it out of the way in an upright window.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.home
    readonly property var featured: reader.featured
    readonly property bool focused: !covered && !Touch.used
    readonly property real cardWidth: metrics.rowCardWidth((metrics.upright ? 250 : 184) * metrics.unit)
    readonly property real rowsTop: metrics.upright ? 0 : 520 * metrics.unit
    // Of an upright window: the room for the series, and how much of it has gone.
    readonly property real headHeight: Math.min(0.54 * height, 900 * metrics.unit)
    readonly property real scrolled: metrics.upright ? rows.contentY - rows.originY : 0
    // What the buttons take of it at the bottom.
    readonly property real hintsRoom: (Touch.used ? 48 : 110) * metrics.unit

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

    Bleed {
        Backdrop {
            id: backdrop

            y: -root.scrolled
            width: parent.width
            height: parent.height
            metrics: root.metrics
            darkFrom: SafeArea.top + (root.metrics.upright ? root.headHeight : root.rowsTop + root.metrics.space7)
            textWidth: root.metrics.upright ? width : SafeArea.left + told.x + told.width
        }
    }

    FeaturedInfo {
        id: told

        x: root.metrics.marginX
        anchors.top: parent.top
        anchors.topMargin: top.headHeight + root.metrics.space4
        anchors.bottom: rows.top
        anchors.bottomMargin: root.metrics.space3
        width: Math.min(1100 * root.metrics.unit, root.width - 2 * root.metrics.marginX)
        visible: !root.metrics.upright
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
        anchors.bottomMargin: top.footHeight
        clip: !root.metrics.upright
        spacing: root.metrics.space4
        bottomMargin: root.metrics.upright ? root.hintsRoom : root.metrics.space7 + root.metrics.space6
        entries: root.view.count
        place: root.view.place
        // Under what the menu has at the top of an upright window.
        preferredHighlightBegin: {
            if (!root.metrics.upright)
                return 0;
            return place === 0 ? root.headHeight : 150 * root.metrics.unit;
        }
        preferredHighlightEnd: root.metrics.upright ? height - root.hintsRoom : Math.min(height, 400 * root.metrics.unit)
        // A finger leaves no row cut at the top.
        snapMode: root.metrics.upright ? ListView.NoSnap : ListView.SnapToItem
        header: root.metrics.upright ? head : null

        function rise(): void {
            cancelFlick();
            lift.restart();
        }

        NumberAnimation {
            id: lift

            target: rows
            property: "contentY"
            to: rows.originY
            duration: Tokens.durationSlow
            easing.type: Tokens.easingMove
        }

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

    Component {
        id: head

        Item {
            width: rows.width
            height: root.headHeight

            Column {
                x: root.metrics.marginX
                anchors.bottom: parent.bottom
                anchors.bottomMargin: root.metrics.space5
                width: parent.width - 2 * x
                spacing: root.metrics.space5
                visible: root.featured.title !== undefined || root.featured.series !== undefined

                Row {
                    spacing: root.metrics.space5

                    Cover {
                        id: cover

                        // Between the menu and the button.
                        height: Math.min(568 * root.metrics.unit, root.headHeight - 142 * root.metrics.unit - 2 * root.metrics.space5 - root.metrics.buttonHeight)
                        width: height / 1.42
                        metrics: root.metrics
                        address: root.featuredCover
                    }

                    FeaturedInfo {
                        width: parent.parent.width - cover.width - parent.spacing
                        height: cover.height
                        featured: root.featured
                        metrics: root.metrics
                    }
                }

                PillButton {
                    // What has the focus says it to a controller.
                    visible: Touch.used
                    width: parent.width
                    metrics: root.metrics
                    focused: true
                    text: root.featured.series !== undefined ? Words.toRead(root.featured) : qsTr("Open")

                    Tap {
                        onTapped: root.reader.choose(root.view.place + 1, root.reader.homeRowAt(root.view.place).column ?? 0)
                    }
                }
            }
        }
    }

    HomeMenu {
        id: top

        reader: root.reader
        metrics: root.metrics
        focused: root.focused && root.view.row < 0
        upright: root.metrics.upright
        scrolled: root.scrolled
        onRisen: rows.rise()
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        anchors.bottomMargin: top.footHeight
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
