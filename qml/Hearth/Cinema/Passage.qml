import QtQuick

// Shows one Scene at a time. When `showing` changes, the next one comes in once
// it is ready, over the one before.
Item {
    id: root

    // Names what is shown; empty for nothing.
    required property string showing
    // The Scene of each.
    default property alias delegate: scenes.delegate
    // Each scene hides the whole of the one before, which stays under it
    // meanwhile.
    property bool covers: false

    // The scene of `showing`.
    property int current: 0
    // The one on the screen, which waits for that.
    property Item front: null

    property string followed

    function follow() {
        if (showing === followed)
            return;
        followed = showing;
        current++;
        if (showing === "")
            front = null;
        else
            entries.append({
                number: current,
                showing: showing
            });
    }

    function remove(index: int) {
        entries.remove(index);
    }

    onShowingChanged: follow()
    Component.onCompleted: follow()

    ListModel {
        id: entries
    }

    Repeater {
        id: scenes

        model: entries
    }
}
