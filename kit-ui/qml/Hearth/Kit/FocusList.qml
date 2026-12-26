import QtQuick
import Hearth.Design
import Hearth.Kit

// A list that slides under the focus, which the state of the application moves.
ListView {
    id: root

    // How many entries there are, and the one that has the focus.
    required property int entries
    required property int place

    // A finger moves it, or threw it.
    readonly property bool slides: moving || glide.running

    // Where it is, whoever moved it.
    function halt() {
        glide.halt();
        cancelFlick();
    }

    // The list goes to the focus only when it changes: this sends it there from
    // wherever it is.
    function follow() {
        glide.halt();
        currentIndex = -1;
        currentIndex = Qt.binding(() => root.place);
    }

    boundsBehavior: Flickable.DragOverBounds
    boundsMovement: Flickable.StopAtBounds
    contentItem.transform: Stretch {
        view: root
    }

    Glide {
        id: glide

        view: root
    }

    model: root.entries
    currentIndex: root.place
    // A new model sends the list back to its start.
    onModelChanged: follow()
    highlightRangeMode: ListView.ApplyRange
    highlightMoveDuration: Tokens.durationSlow
    highlightMoveVelocity: -1

    Connections {
        target: Touch

        // A finger may have left the focus out of sight.
        function onUsedChanged() {
            if (!Touch.used)
                root.follow();
        }
    }
}
