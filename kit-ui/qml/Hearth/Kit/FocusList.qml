import QtQuick
import Hearth.Design

// A list that slides under the focus, which the state of the application moves.
ListView {
    id: root

    // How many entries there are, and the one that has the focus.
    required property int entries
    required property int place

    // A finger moves it too where the application lets it.
    interactive: false
    boundsBehavior: Flickable.StopAtBounds
    model: entries
    currentIndex: place
    // A new model sends the list back to its start.
    onModelChanged: currentIndex = Qt.binding(() => place)
    highlightRangeMode: ListView.ApplyRange
    highlightMoveDuration: Tokens.durationSlow
    highlightMoveVelocity: -1
}
