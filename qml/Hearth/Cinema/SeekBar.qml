pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// Whether the film plays and where it is, with its scenes and, after a jump, the
// place that was watched before; while the viewer looks for another place, that
// place. The button and the bar have the focus together: confirming pauses and
// plays. The bar of a channel ends with what it shows now.
Item {
    id: root

    required property Player player
    required property WindowMetrics metrics
    required property bool focused

    readonly property bool searching: player.target >= 0
    readonly property real place: searching ? player.target : player.position
    // How far behind a channel is; 0 when it is live. It goes on on its own.
    readonly property real behind: player.live && player.length > 0 ? player.behind(place) : 0
    // Where the knob is.
    readonly property real reached: player.live && behind === 0 ? player.length : place
    // There is another place to go to in a channel.
    readonly property bool shown: !player.live || player.seekable
    // Where the film would go on without the search, or the place before the
    // last jump.
    readonly property real mark: searching ? player.position : player.mark

    function across(position: real): real {
        const length = player.length - player.start;
        if (length <= 0)
            return 0;
        return track.width * Math.max(0, Math.min(1, (position - player.start) / length));
    }

    implicitHeight: track.height + elapsed.height + metrics.space3

    ActionButton {
        id: toggle

        x: -inset
        anchors.verticalCenter: track.verticalCenter
        metrics: root.metrics
        icon: root.searching || root.player.paused ? Icons.path("play") : KitIcons.path("pause")
        focused: root.focused
        enabled: root.opacity === 1 && !root.player.awaitsTap
        onTapped: root.player.touchControl(Cinema.Bar)
    }

    MultiPointTouchArea {
        function seek(finger: var): void {
            const across = Math.max(0, Math.min(1, finger.x / width));
            root.player.touchBar(root.player.start + across * (root.player.length - root.player.start));
        }

        anchors.left: track.left
        anchors.right: track.right
        anchors.verticalCenter: track.verticalCenter
        height: Math.max(root.metrics.buttonHeight, root.metrics.leastTouch)
        enabled: root.player.seekable && root.opacity === 1 && !root.player.awaitsTap
        mouseEnabled: false
        maximumTouchPoints: 1
        onPressed: fingers => seek(fingers[0])
        onUpdated: fingers => seek(fingers[0])
        onReleased: root.player.leaveBar()
        onCanceled: root.player.cancelBar()
    }

    Rectangle {
        id: track

        visible: root.shown
        anchors.left: toggle.right
        anchors.leftMargin: root.metrics.space4
        anchors.right: parent.right
        height: 12 * root.metrics.unit
        radius: height / 2
        color: Qt.rgba(1, 1, 1, 0.28)

        Rectangle {
            width: root.across(root.reached)
            height: parent.height
            radius: parent.radius
            color: Tokens.focusRing
        }

        Repeater {
            // The first scene starts with the film.
            model: root.player.scenes.filter(start => start > 0)

            delegate: Rectangle {
                required property real modelData

                x: root.across(modelData) - width / 2
                width: 4 * root.metrics.unit
                height: track.height
                color: Tokens.bgBase
            }
        }

        Rectangle {
            visible: root.mark >= 0
            x: root.across(root.mark) - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: 5 * root.metrics.unit
            height: 36 * root.metrics.unit
            radius: width / 2
            color: Tokens.textTertiary
        }

        Rectangle {
            x: root.across(root.reached) - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: 42 * root.metrics.unit
            height: width
            radius: width / 2
            color: Tokens.focusRing
            border.color: Tokens.bgBase
            border.width: root.metrics.focusGap
            scale: root.focused ? 1 : 0.7

            Behavior on scale {
                NumberAnimation {
                    duration: Tokens.durationFast
                }
            }
        }
    }

    Loader {
        active: root.player.held
        x: Math.max(0, Math.min(root.width - width, track.x + root.across(root.reached) - width / 2))
        anchors.bottom: track.top
        anchors.bottomMargin: root.metrics.space6
        sourceComponent: ScrubPreview {
            player: root.player
            metrics: root.metrics
        }
    }

    UiText {
        id: elapsed

        anchors.left: track.left
        anchors.bottom: parent.bottom
        visible: root.shown && text !== ""
        text: {
            if (!root.player.live)
                return root.player.clock(root.place);
            //: How far behind a channel is, such as −4:20.
            return root.behind > 0 ? qsTr("−%1").arg(root.player.clock(root.behind)) : "";
        }
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Label
        font.features: ({
                "tnum": 1
            })
    }

    UiText {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        visible: root.player.length > 0 && root.shown
        text: {
            if (root.player.live)
                //: What a channel shows now.
                return qsTr("Live");
            //: The time left until the end of the film, such as −9:41.
            return qsTr("−%1").arg(root.player.clock(root.player.length - root.place));
        }
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Label
        font.features: elapsed.font.features
    }
}
