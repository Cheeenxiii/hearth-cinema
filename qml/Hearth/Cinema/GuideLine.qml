pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// A channel, and what it shows along the hours of the guide.
Item {
    id: root

    required property Browser browser
    required property int channel
    // The room for the channel, on the left.
    required property real names
    // Of what it shows.
    required property real cellHeight
    // Where the hours start, and how wide a millisecond is.
    required property real from
    required property real scaling
    required property WindowMetrics metrics

    readonly property var described: browser.edition > 0 ? browser.channelAt(channel) : ({})

    // Beside the programmes, or over them.
    Item {
        id: channelName

        width: root.names || root.width
        height: root.names ? root.height : root.height - programmes.height
    }

    UiText {
        id: number

        anchors.verticalCenter: channelName.verticalCenter
        width: 64 * root.metrics.unit
        text: root.described.number ?? ""
        elide: Text.ElideRight
        color: Tokens.textTertiary
        metrics: root.metrics
        textStyle: UiText.Caption
    }

    Image {
        id: logo

        anchors.left: number.right
        anchors.verticalCenter: channelName.verticalCenter
        width: 150 * root.metrics.unit
        height: 56 * root.metrics.unit
        source: root.described.logo && width > 0 ? root.described.logo + Math.ceil(width * Screen.devicePixelRatio) : ""
        fillMode: Image.PreserveAspectFit
        horizontalAlignment: Image.AlignLeft
    }

    UiText {
        anchors.left: number.right
        anchors.verticalCenter: channelName.verticalCenter
        width: channelName.width - x - root.metrics.space3
        visible: logo.status !== Image.Ready && logo.status !== Image.Loading
        text: root.described.name ?? ""
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Body
    }

    Item {
        id: programmes

        x: root.names
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 4 * root.metrics.unit
        width: parent.width - x
        height: root.cellHeight
        clip: true

        Repeater {
            model: root.browser.edition > 0 ? root.browser.programmeCount(root.channel) : 0

            Rectangle {
                id: cell

                required property int index

                readonly property var programme: root.browser.edition > 0 ? root.browser.programmeAt(root.channel, index) : ({})
                readonly property bool isPlace: root.browser.menu < 0 && root.browser.channel === root.channel && root.browser.programme === index
                readonly property bool focused: isPlace && !Touch.used
                readonly property bool over: (programme.until ?? 0) <= root.browser.guideNow
                readonly property real padding: 20 * root.metrics.unit

                x: ((programme.from ?? 0) - root.from) * root.scaling
                width: Math.max(0, ((programme.until ?? 0) - (programme.from ?? 0)) * root.scaling - 6 * root.metrics.unit)
                height: parent.height
                visible: x < programmes.width && x + width > 0
                radius: root.metrics.radiusSmall
                // What a finger has chosen is told above the guide.
                color: isPlace && Touch.used ? Tokens.strokeStrong : Tokens.bgElevated
                border.color: Tokens.focusRing
                border.width: focused ? root.metrics.focusRingWidth : 0

                Tap {
                    onTapped: root.browser.touch(Browse.GuideCell, root.channel, cell.index)
                }

                UiText {
                    // What has started before the hours on the screen is still
                    // named.
                    x: Math.max(0, -cell.x) + cell.padding
                    anchors.verticalCenter: parent.verticalCenter
                    width: cell.width - x - cell.padding
                    visible: width > cell.padding
                    text: {
                        if (cell.programme.name !== undefined)
                            return cell.programme.name;
                        //: The guide does not tell what the channel shows then.
                        return root.browser.programmesPending ? "" : qsTr("No information");
                    }
                    elide: Text.ElideRight
                    color: {
                        if (cell.focused)
                            return Tokens.textPrimary;
                        return cell.over || cell.programme.name === undefined ? Tokens.textTertiary : Tokens.textSecondary;
                    }
                    metrics: root.metrics
                    textStyle: UiText.Label
                }
            }
        }
    }

    // Now.
    Rectangle {
        x: programmes.x + (root.browser.guideNow - root.from) * root.scaling
        anchors.bottom: parent.bottom
        visible: x >= programmes.x
        width: 3 * root.metrics.unit
        height: root.names ? root.height : programmes.height
        color: Tokens.textPrimary
    }
}
