pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// What can be done with what has the focus, in a panel from the left.
Item {
    id: root

    required property Music music
    required property WindowMetrics metrics

    readonly property bool shown: music.options.choices !== undefined
    // They are still seen as the panel leaves.
    property var options: ({})

    function icon(choice: string): string {
        switch (choice) {
        case "next":
            return KitIcons.path("skip-forward");
        case "queue":
            return KitIcons.path("queue");
        case "list":
            return Icons.path("plus");
        case "unlist":
            return Icons.path("x");
        case "download":
            return Icons.path("download-simple");
        case "cancel":
            return Icons.path("x");
        case "remove":
            return Icons.path("trash");
        case "album":
            return Icons.path("disc");
        default:
            return Icons.path("user");
        }
    }

    function label(choice: string): string {
        switch (choice) {
        case "next":
            //: Plays an album or a song after the one that plays.
            return qsTr("Play next");
        case "queue":
            return qsTr("Add to the queue");
        case "list":
            return qsTr("Add to my list");
        case "unlist":
            return qsTr("Remove from my list");
        case "download":
            //: Copies songs from the server, to listen to them without it.
            return qsTr("Download");
        case "cancel":
            return qsTr("Cancel the download");
        case "remove":
            return qsTr("Remove the download");
        case "album":
            return qsTr("See the album");
        default:
            return qsTr("See the artist");
        }
    }

    function title(): string {
        switch (options.about) {
        case "playlist":
            return Words.playlist(options);
        case "album":
            return Words.title(options);
        default:
            return options.title ?? "";
        }
    }

    enabled: shown
    opacity: shown ? 1 : 0
    visible: opacity > 0

    Behavior on opacity {
        id: fade

        NumberAnimation {
            duration: fade.targetValue > 0 ? Tokens.durationBase : Tokens.durationLeave
            easing.type: fade.targetValue > 0 ? Tokens.easingEnter : Tokens.easingExit
        }
    }

    Binding {
        root.options: root.music.options
        when: root.shown
        restoreMode: Binding.RestoreNone
    }

    Rectangle {
        anchors.fill: parent
        color: Tokens.scrim

        Tap {
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: root.music.goBack()
        }
    }

    Rectangle {
        x: root.shown || Motion.reduced ? 0 : -root.metrics.panelSlide
        width: root.metrics.overlayPanelWidth + SafeArea.left
        height: parent.height
        color: Tokens.bgOverlay

        // Nothing under it is touched.
        Tap {
            gesturePolicy: TapHandler.ReleaseWithinBounds
        }

        Behavior on x {
            enabled: !Motion.reduced

            SpringAnimation {
                spring: Tokens.panelSpring
                damping: Tokens.panelDamping
                epsilon: root.metrics.travelEpsilon
            }
        }

        // Behind the edge of the screen, for the spring to pass it.
        Rectangle {
            anchors.right: parent.left
            width: root.metrics.panelSlide
            height: parent.height
            color: parent.color
        }

        CardPicture {
            id: cover

            x: SafeArea.left + root.metrics.panelPaddingX + root.metrics.rowPadding
            y: SafeArea.top + root.metrics.panelPaddingY
            width: 120 * root.metrics.unit
            height: width
            radius: root.options.about === "artist" ? width / 2 : root.metrics.radiusSmall
            metrics: root.metrics
            address: root.options.cover ?? ""

            NoCover {
                visible: cover.address === "" || cover.status === Image.Error
            }
        }

        Column {
            anchors.left: cover.right
            anchors.leftMargin: root.metrics.space4
            anchors.right: parent.right
            anchors.rightMargin: root.metrics.panelPaddingX
            anchors.verticalCenter: cover.verticalCenter

            UiText {
                width: parent.width
                metrics: root.metrics
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                text: root.title()
            }

            UiText {
                width: parent.width
                visible: text !== ""
                metrics: root.metrics
                textStyle: UiText.Caption
                color: Tokens.textSecondary
                elide: Text.ElideRight
                text: root.options.about === "song" ? root.options.artist ?? "" : Words.songs(root.options.count ?? 0)
            }
        }

        Column {
            anchors.top: cover.bottom
            anchors.topMargin: root.metrics.space5
            x: SafeArea.left + root.metrics.panelPaddingX
            width: parent.width - x - root.metrics.panelPaddingX
            transform: Nudge {
                id: push

                metrics: root.metrics
            }

            Repeater {
                model: root.options.choices ?? []

                delegate: RowFrame {
                    id: row

                    required property int index
                    required property string modelData

                    readonly property bool leads: modelData === "album" || modelData === "artist"

                    width: parent.width
                    height: Math.max(implicitHeight, root.metrics.touchTarget)
                    metrics: root.metrics
                    leadingWidth: root.metrics.iconRow
                    focused: root.shown && index === root.options.focus && !Touch.used

                    Tap {
                        gesturePolicy: TapHandler.ReleaseWithinBounds
                        onTapped: root.music.touch(Touching.Choice, row.index, 0)
                    }

                    PathShape {
                        x: root.metrics.rowPadding
                        anchors.verticalCenter: parent.verticalCenter
                        path: root.icon(row.modelData)
                        drawingSize: Icons.viewBoxSize
                        size: root.metrics.iconRow
                        color: Tokens.textPrimary
                    }

                    UiText {
                        anchors.left: parent.left
                        anchors.leftMargin: row.contentX
                        anchors.right: row.leads ? caret.left : parent.right
                        anchors.rightMargin: row.leads ? 0 : root.metrics.rowPadding
                        anchors.verticalCenter: parent.verticalCenter
                        metrics: root.metrics
                        elide: Text.ElideRight
                        text: root.label(row.modelData)
                    }

                    Icon {
                        id: caret

                        anchors.right: parent.right
                        anchors.rightMargin: root.metrics.rowPadding - root.metrics.chevronOffset
                        anchors.verticalCenter: parent.verticalCenter
                        visible: row.leads
                        name: "caret-right"
                        size: root.metrics.chevronSize
                        color: Tokens.textSecondary
                    }
                }
            }
        }

        HintBar {
            x: SafeArea.left + root.metrics.panelPaddingX
            anchors.bottomMargin: root.metrics.marginBottom + SafeArea.bottom
            visible: !Touch.used
            metrics: root.metrics
            buttonLabels: root.music.buttonLabels
            confirmsRight: root.music.confirmsRight
            hints: [
                {
                    button: HintBar.Back,
                    label: qsTr("Back")
                },
                {
                    button: HintBar.Accept,
                    label: qsTr("Choose")
                }
            ]
        }
    }

    Connections {
        target: root.music
        enabled: root.shown

        function onNudged(direction) {
            push.play(direction);
        }
    }
}
