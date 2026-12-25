pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The episodes or the channels side by side, over the one that plays.
Column {
    id: root

    required property Player player
    required property Browser browser
    required property Metrics metrics

    // The row opens around the one that plays.
    Component.onCompleted: cards.positionViewAtIndex(cards.place, ListView.Center)

    RowHeading {
        width: parent.width
        text: root.player.live ? qsTr("Channels") : qsTr("Episodes")
        metrics: root.metrics
    }

    CardRow {
        id: cards

        width: parent.width
        height: 330 * root.metrics.unit
        cardWidth: 392 * root.metrics.unit
        metrics: root.metrics
        entries: root.player.live ? root.browser.channelCount() : root.browser.besideCount()
        place: root.player.chosen
        delegate: root.player.live ? channel : episode
        onMovementStarted: root.player.touchList()
        onMovementEnded: root.player.touchList()
    }

    Component {
        id: channel

        ChannelCard {
            required property int index

            width: cards.cardWidth
            height: cards.height
            channel: root.browser.edition > 0 ? root.browser.channelAt(index) : ({})
            programme: root.browser.edition > 0 ? root.browser.programmeShown(index, root.browser.guideNow) : ({})
            current: index === root.player.current
            focused: index === root.player.chosen
            metrics: root.metrics

            Tap {
                onTapped: root.player.touchPlace(parent.index)
            }
        }
    }

    Component {
        id: episode

        EpisodeCard {
            required property int index

            width: cards.cardWidth
            height: cards.height
            episode: root.browser.edition > 0 ? root.browser.besideAt(index) : ({})
            current: index === root.player.current
            focused: index === root.player.chosen
            metrics: root.metrics

            Tap {
                onTapped: root.player.touchPlace(parent.index)
            }
        }
    }
}
