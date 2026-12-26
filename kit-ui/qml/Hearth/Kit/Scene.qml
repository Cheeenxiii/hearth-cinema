import QtQuick
import Hearth.Design
import Hearth.Kit

// What a Passage shows. Once another takes its place it is a still picture:
// what it was bound to is already about the other.
Fading {
    id: root

    required property int number
    required property string showing
    // Whether all of it can be drawn.
    property bool ready: true
    // How long the one before waits for that, in milliseconds; 0 for as long as
    // it takes.
    property int patience: 400

    readonly property Passage passage: parent as Passage
    readonly property bool current: passage !== null && number === passage.current
    property bool late: false
    property bool arrived: false
    // There is a picture of it to leave as.
    property bool pictured: true
    // Under or over the others: see `depthOf` of Passage.
    required property int level

    function arrive() {
        if (!current || !ready && !late)
            return;
        uncovered = passage.front !== null && passage.front.z > z;
        passage.front = root;
        arrived = true;
    }

    anchors.fill: parent
    z: level
    enabled: current
    shown: arrived && passage !== null && (passage.front === root || passage.covers && passage.front !== null && passage.front.z > z)
    visible: opacity > 0 && (current || pictured)
    // While a finger moves what it holds, the picture is of no use, and would have all
    // of it drawn twice. A page that something else than a finger closes then has none,
    // and leaves at once.
    layer.enabled: !current || !whole || !Sliding.alone
    layer.live: current

    // Once the rest of what it is bound to has followed `showing`.
    onReadyChanged: Qt.callLater(arrive)
    onLateChanged: arrive()
    onSettled: Qt.callLater(passage.tidy)
    Component.onCompleted: Qt.callLater(arrive)

    Connections {
        target: root.passage

        function onLeaving(): void {
            if (root.current)
                root.pictured = root.layer.enabled;
        }
    }

    Timer {
        interval: root.patience
        running: root.patience > 0 && root.current && !root.ready
        onTriggered: root.late = true
    }
}
