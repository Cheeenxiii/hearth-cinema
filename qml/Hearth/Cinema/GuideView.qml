pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// What the channels show, along the same hours, and what has the focus.
Item {
    id: root

    required property Browser browser
    // As Browser.programmeAt() describes what has the focus.
    required property var programme
    required property Metrics metrics

    readonly property real halfHour: 30 * 60 * 1000
    readonly property real names: 290 * metrics.unit
    readonly property real lineHeight: 88 * metrics.unit
    // How wide a millisecond is.
    readonly property real scaling: hours.width / browser.guideShown()
    readonly property real start: Math.floor(browser.guideNow / halfHour) * halfHour

    // Where the hours on the screen start, while they move.
    property real from: browser.guideFrom

    Behavior on from {
        NumberAnimation {
            duration: Tokens.durationSlow
            easing.type: Tokens.easingMove
        }
    }

    Passage {
        x: root.metrics.marginX
        anchors.bottom: guide.top
        anchors.bottomMargin: root.metrics.space5
        width: 1000 * root.metrics.unit
        height: 380 * root.metrics.unit
        // Every part of a line has a name of its own, known or not.
        showing: root.programme.id ?? `${root.browser.channel} ${root.programme.from}`

        Scene {
            ProgrammeInfo {
                anchors.bottom: parent.bottom
                width: parent.width
                programme: root.programme
                pending: root.browser.programmesPending
                channel: root.browser.edition > 0 ? root.browser.channelAt(root.browser.channel) : ({})
                metrics: root.metrics
            }
        }
    }

    Item {
        id: guide

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 112 * root.metrics.unit
        height: hours.height + lines.height

        Item {
            id: hours

            x: root.names
            width: parent.width - x
            height: 44 * root.metrics.unit
            clip: true

            Repeater {
                // Those that the guide goes to, and the last of them.
                model: 25

                UiText {
                    required property int index

                    readonly property real time: root.start + index * root.halfHour

                    x: (time - root.from) * root.scaling
                    text: new Date(time).toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
                    color: Tokens.textTertiary
                    metrics: root.metrics
                    textStyle: UiText.Caption
                }
            }
        }

        ListView {
            id: lines

            anchors.top: hours.bottom
            width: parent.width
            height: 4 * root.lineHeight
            clip: true
            interactive: false
            model: root.browser.edition > 0 ? root.browser.channelCount() : 0
            currentIndex: root.browser.channel
            // A new model sends the list back to its start.
            onModelChanged: currentIndex = Qt.binding(() => root.browser.channel)
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: 0
            preferredHighlightEnd: height
            highlightMoveDuration: Tokens.durationBase
            highlightMoveVelocity: -1

            delegate: GuideLine {
                required property int index

                width: lines.width
                height: root.lineHeight
                browser: root.browser
                channel: index
                names: root.names
                from: root.from
                scaling: root.scaling
                metrics: root.metrics
            }
        }

        Rectangle {
            x: hours.x + (root.browser.guideNow - root.from) * root.scaling
            anchors.top: lines.top
            anchors.bottom: lines.bottom
            visible: x >= hours.x && root.browser.channelCount() > 0
            width: 3 * root.metrics.unit
            color: Tokens.textPrimary
        }
    }
}
