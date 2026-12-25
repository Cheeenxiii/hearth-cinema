import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// An episode of a list: its picture, and what it is about.
Item {
    id: root

    // As Browser.episodeAt() describes it.
    required property var episode
    // As Browser.episodeDownload() describes it.
    required property var download
    required property bool focused
    // The focus is on the download instead.
    required property bool aimsAtDownload
    required property Metrics metrics

    signal chosen
    signal downloadChosen

    Tap {
        onTapped: root.chosen()
    }

    component Label: UiText {
        width: parent.width
        elide: Text.ElideRight
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Caption
    }

    EpisodePicture {
        id: card

        width: 392 * root.metrics.unit
        height: 220 * root.metrics.unit
        episode: root.episode
        focused: root.focused
        metrics: root.metrics
    }

    Column {
        anchors.left: card.right
        anchors.leftMargin: 36 * root.metrics.unit
        anchors.right: button.left
        anchors.rightMargin: anchors.leftMargin
        anchors.verticalCenter: card.verticalCenter
        spacing: 6 * root.metrics.unit

        Label {
            text: card.name
            color: Tokens.textPrimary
            textStyle: UiText.Body
        }

        Label {
            visible: text !== ""
            text: root.episode.synopsis ?? ""
            wrapMode: Text.WordWrap
            maximumLineCount: 3
            textStyle: UiText.Label
        }

        Row {
            spacing: root.metrics.space2

            Label {
                width: implicitWidth
                visible: text !== ""
                //: How long an episode lasts, in minutes.
                text: root.episode.minutes === undefined ? "" : qsTr("%1 min").arg(root.episode.minutes)
            }

            Label {
                width: implicitWidth
                visible: root.episode.watched === true && root.episode.minutes !== undefined
                text: "·"
            }

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.episode.watched === true
                name: "check"
                size: root.metrics.captionSize
                color: Tokens.textSecondary
            }

            Label {
                width: implicitWidth
                visible: root.episode.watched === true
                //: The viewer has seen this episode to its end.
                text: qsTr("Watched")
            }

            Label {
                width: implicitWidth
                visible: status.text !== "" && root.episode.minutes !== undefined
                text: "·"
            }

            Label {
                id: status

                width: implicitWidth
                visible: text !== ""
                text: {
                    const progress = DownloadWords.progress(root.download);
                    if (progress === "")
                        return "";
                    //: Said of an episode, with its size on the disk.
                    return (root.download.state === Browse.Downloaded ? qsTr("Downloaded, %1") :
                        //: Said of an episode, with how far it is or why it waits.
                        qsTr("Download: %1")).arg(progress);
                }
            }
        }
    }

    DownloadButton {
        id: button

        anchors.right: parent.right
        anchors.verticalCenter: card.verticalCenter
        visible: root.episode.downloadable === true
        download: root.download
        focused: root.aimsAtDownload && !Touch.used
        metrics: root.metrics

        Tap {
            gesturePolicy: TapHandler.WithinBounds
            onTapped: root.downloadChosen()
        }
    }
}
