pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// An album: its cover, what to do with it, and its songs.
Item {
    id: root

    required property Music music
    required property Metrics metrics

    readonly property var browse: music.browse
    readonly property int place: browse.album ?? -1
    readonly property var album: music.edition, music.albumAt(place)

    Column {
        x: root.metrics.marginX
        y: 110 * root.metrics.unit
        width: 520 * root.metrics.unit

        Cover {
            width: parent.width
            height: width
            metrics: root.metrics
            cover: root.album.cover ?? ""
        }

        UiText {
            width: parent.width
            topPadding: root.metrics.space5
            metrics: root.metrics
            textStyle: UiText.Heading
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            text: Words.title(root.album)
        }

        UiText {
            width: parent.width
            visible: text !== ""
            metrics: root.metrics
            color: Tokens.textSecondary
            elide: Text.ElideRight
            text: Words.artist(root.album)
        }

        UiText {
            width: parent.width
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textTertiary
            elide: Text.ElideRight
            text: Words.about(root.album)
        }
    }

    Row {
        id: actions

        x: 700 * root.metrics.unit
        y: 110 * root.metrics.unit
        spacing: root.metrics.space3

        WayPill {
            metrics: root.metrics
            icon: Icons.path("play")
            text: qsTr("Listen")
            focused: root.browse.spot === Browse.Listen
        }

        WayPill {
            metrics: root.metrics
            icon: KitIcons.path("shuffle")
            text: qsTr("Shuffle")
            focused: root.browse.spot === Browse.Shuffle
        }
    }

    FocusList {
        id: songs

        anchors.left: actions.left
        anchors.leftMargin: -root.metrics.rowPadding
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.marginX - root.metrics.rowPadding
        anchors.top: actions.bottom
        anchors.topMargin: root.metrics.space4
        // As many whole rows as fit above the hints.
        height: Math.floor((parent.height - y - 120 * root.metrics.unit) / root.metrics.rowHeight) * root.metrics.rowHeight
        clip: true
        entries: root.album.count ?? 0
        place: Math.max(0, root.browse.song ?? 0)
        preferredHighlightBegin: root.metrics.rowHeight
        preferredHighlightEnd: height - root.metrics.rowHeight

        // It opens on the song that has the focus, even the last one.
        Component.onCompleted: positionViewAtIndex(place, ListView.Contain)

        delegate: RowFrame {
            id: row

            required property int index

            readonly property var song: (root.music.edition, root.music.song, root.music.songOf(root.place, index))

            width: songs.width
            metrics: root.metrics
            leadingWidth: root.metrics.iconRow
            textHeight: names.height
            focused: root.browse.spot === Browse.Song && root.browse.song === index

            Icon {
                anchors.left: parent.left
                anchors.leftMargin: root.metrics.rowPadding
                anchors.verticalCenter: parent.verticalCenter
                visible: row.song.playing === true
                name: "speaker-high"
                size: root.metrics.iconRow
                color: Tokens.textPrimary
            }

            UiText {
                anchors.left: parent.left
                anchors.leftMargin: root.metrics.rowPadding
                anchors.verticalCenter: parent.verticalCenter
                visible: row.song.playing !== true
                metrics: root.metrics
                color: Tokens.textTertiary
                text: row.song.number ?? ""
            }

            Column {
                id: names

                anchors.left: parent.left
                anchors.leftMargin: row.contentX
                anchors.right: length.left
                anchors.rightMargin: root.metrics.space4
                anchors.verticalCenter: parent.verticalCenter

                UiText {
                    width: parent.width
                    metrics: root.metrics
                    elide: Text.ElideRight
                    text: row.song.title ?? ""
                }

                UiText {
                    width: parent.width
                    visible: text !== ""
                    metrics: root.metrics
                    textStyle: UiText.Caption
                    color: Tokens.textSecondary
                    elide: Text.ElideRight
                    text: row.song.artist ?? ""
                }
            }

            UiText {
                id: length

                anchors.right: parent.right
                anchors.rightMargin: root.metrics.rowPadding
                anchors.verticalCenter: parent.verticalCenter
                metrics: root.metrics
                textStyle: UiText.Label
                color: Tokens.textSecondary
                text: row.song.length > 0 ? Clock.time(row.song.length) : ""
                font.features: ({
                        "tnum": 1
                    })
            }
        }
    }
}
