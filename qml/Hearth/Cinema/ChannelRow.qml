pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The channels side by side, over the one that plays.
Column {
    id: root

    required property Player player
    required property Browser browser
    required property Metrics metrics

    // The row opens around the channel that plays.
    Component.onCompleted: cards.positionViewAtIndex(cards.column, ListView.Center)

    RowHeading {
        width: parent.width
        text: qsTr("Channels")
        metrics: root.metrics
    }

    CardRow {
        id: cards

        width: parent.width
        height: 330 * root.metrics.unit
        cardWidth: 392 * root.metrics.unit
        metrics: root.metrics
        count: root.browser.channelCount()
        column: root.player.chosenChannel

        delegate: ChannelCard {
            required property int index

            width: cards.cardWidth
            height: cards.height
            channel: root.browser.edition > 0 ? root.browser.channelAt(index) : ({})
            programme: root.browser.edition > 0 ? root.browser.programmeShown(index, root.browser.guideNow) : ({})
            current: index === root.player.channel
            focused: index === root.player.chosenChannel
            metrics: root.metrics
        }
    }
}
