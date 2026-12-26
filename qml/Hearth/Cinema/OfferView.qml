import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// What is offered over the film: to skip its intro, or the video that follows
// once the credits start.
Item {
    id: root

    required property Player player
    required property WindowMetrics metrics

    Fading {
        anchors.fill: parent
        shown: root.player.offer === Cinema.SkipIntro

        ActionPill {
            x: root.metrics.marginX
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 110 * root.metrics.unit
            label: qsTr("Skip intro")
            focused: true
            // It stands out by itself under a finger.
            current: true
            overFilm: true
            metrics: root.metrics
            onTapped: root.player.touchControl(Cinema.SkipIntro)
        }
    }

    Fading {
        id: next

        anchors.fill: parent
        shown: root.player.offer === Cinema.Next
        // It keeps what it says while it leaves.
        layer.enabled: true
        layer.live: shown

        Rectangle {
            id: card

            readonly property real wanted: 980 * root.metrics.unit

            anchors.right: parent.right
            anchors.rightMargin: root.metrics.marginX
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 64 * root.metrics.unit
            width: Math.min(wanted, root.width - 2 * root.metrics.marginX)
            height: content.height + 2 * content.x
            radius: root.metrics.radiusLarge
            color: Tokens.bgElevated

            Row {
                id: content

                x: 28 * root.metrics.unit
                y: x
                spacing: x

                Card {
                    id: still

                    anchors.verticalCenter: parent.verticalCenter
                    // An upright phone has the width of the buttons alone.
                    visible: card.width === card.wanted
                    width: 300 * root.metrics.unit
                    height: width * 9 / 16
                    address: root.player.nextStill
                    focused: false
                    metrics: root.metrics
                }

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: card.width - 2 * content.x - (still.visible ? still.width + content.spacing : 0)

                    UiText {
                        text: {
                            if (root.player.nextIn < 0)
                                return qsTr("Next episode");
                            //: %1 is how many seconds are left before it starts.
                            return qsTr("Next episode in %1 s").arg(root.player.nextIn);
                        }
                        color: Tokens.textSecondary
                        metrics: root.metrics
                        textStyle: UiText.Label
                    }

                    UiText {
                        width: parent.width
                        text: root.player.nextTitle
                        elide: Text.ElideRight
                        metrics: root.metrics
                        textStyle: UiText.Heading
                    }

                    Row {
                        topPadding: 18 * root.metrics.unit
                        spacing: root.metrics.space3

                        ActionPill {
                            icon: Icons.path("play")
                            //: Plays the next episode.
                            label: qsTr("Watch")
                            focused: !root.player.declines
                            current: true
                            overFilm: true
                            metrics: root.metrics
                            onTapped: root.player.touchControl(Cinema.Next)
                        }

                        ActionPill {
                            //: Goes on with this episode instead of the next one.
                            label: qsTr("Watch the credits")
                            focused: root.player.declines
                            current: true
                            overFilm: true
                            metrics: root.metrics
                            onTapped: root.player.decline()
                        }
                    }
                }
            }
        }
    }
}
