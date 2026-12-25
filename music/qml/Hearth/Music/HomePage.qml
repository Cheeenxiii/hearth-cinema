pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// The album that has the focus, in words, and the rows at the bottom.
Item {
    id: root

    required property Music music
    required property Metrics metrics

    readonly property var browse: music.browse
    readonly property var featured: browse.featured
    readonly property real cardWidth: metrics.libraryTile

    function heading(about: int): string {
        return about === Browse.Played ? qsTr("Recently played") : qsTr("Recently added");
    }

    Column {
        x: root.metrics.marginX
        y: root.metrics.contentTop + root.metrics.space6
        width: root.width - 2 * x
        spacing: root.metrics.space2

        UiText {
            width: parent.width
            metrics: root.metrics
            textStyle: UiText.Display
            elide: Text.ElideRight
            text: Words.title(root.featured)
        }

        UiText {
            width: parent.width
            metrics: root.metrics
            textStyle: UiText.Caption
            color: Tokens.textSecondary
            elide: Text.ElideRight
            text: Words.about(root.featured)
        }
    }

    FocusList {
        id: rows

        readonly property real rowHeight: 410 * root.metrics.unit

        anchors.fill: parent
        anchors.topMargin: 490 * root.metrics.unit
        anchors.bottomMargin: 120 * root.metrics.unit
        clip: true
        entries: root.browse.rows
        place: root.browse.row
        preferredHighlightBegin: 0
        preferredHighlightEnd: rowHeight
        // The last row comes to the top too.
        footer: Item {
            width: 1
            height: rows.height - rows.rowHeight
        }

        delegate: Column {
            id: line

            required property int index

            readonly property bool current: index === root.browse.row
            readonly property var row: root.music.edition, root.music.rowAt(index)
            readonly property int column: root.browse, root.music.columnOf(index)

            width: rows.width
            height: rows.rowHeight
            opacity: current ? 1 : 0.45

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }

            RowHeading {
                width: parent.width
                metrics: root.metrics
                text: root.heading(line.row.about)
            }

            CardRow {
                width: parent.width
                height: rows.rowHeight - 80 * root.metrics.unit
                cardWidth: root.cardWidth
                metrics: root.metrics
                entries: line.row.count ?? 0
                place: line.column

                delegate: CoverCard {
                    required property int index

                    readonly property var album: root.music.edition, root.music.cardAt(line.index, index)

                    width: root.cardWidth
                    metrics: root.metrics
                    cover: album.cover ?? ""
                    title: Words.title(album)
                    focused: !root.browse.inMenu && line.current && index === line.column
                }
            }
        }
    }
}
