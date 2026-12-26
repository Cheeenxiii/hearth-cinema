import QtQuick
import Hearth.Design
import Hearth.Kit

// A list that slides under the focus, which the state of the application moves.
ListView {
    id: root

    // How many entries there are, and the one that has the focus.
    required property int entries
    required property int place
    // The first one on the screen where a finger left it; -1 before.
    property int keptAt: -1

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

    // The window has turned: what was on the screen, or has the focus, still is.
    function settle() {
        if (Touch.used && keptAt >= 0)
            positionViewAtIndex(keptAt, ListView.Beginning);
        else
            follow();
    }

    Window.onWidthChanged: Qt.callLater(settle)
    onMovementEnded: keptAt = indexAt(contentX, contentY)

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
    onModelChanged: {
        keptAt = -1;
        follow();
    }
    highlightRangeMode: ListView.ApplyRange
    // What a finger opens stays where it was touched.
    highlightFollowsCurrentItem: !Touch.used
    // What comes next is read before it is seen.
    cacheBuffer: Math.max(0, orientation === ListView.Horizontal ? width : height)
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
