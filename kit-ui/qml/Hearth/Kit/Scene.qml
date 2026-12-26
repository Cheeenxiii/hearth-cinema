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
    // Its picture was drawn, for it to leave as.
    property bool pictured: false
    // It does not come back once it leaves.
    property bool gone: false
    required property int depth
    // Whether the one on the screen is over it.
    readonly property bool under: passage !== null && passage.front !== null && (passage.front.z > z || passage.front.z === z && passage.frontNumber > number)

    function arrive() {
        if (!current || !ready && !late)
            return;
        uncovered = passage.front !== null && (passage.front.z > z || passage.frontShowing === showing);
        passage.frontNumber = number;
        passage.frontShowing = showing;
        passage.front = root;
        arrived = true;
    }

    function leave() {
        gone = !shown;
    }

    anchors.fill: parent
    z: depth
    enabled: current
    shown: arrived && !gone && passage !== null && (passage.front === root || passage.covers && under)
    visible: opacity > 0 && (current || pictured)
    // While a finger moves what it holds, the picture is of no use, and would have all
    // of it drawn twice. A page that something else than a finger closes then has none,
    // and leaves at once.
    readonly property bool direct: current && whole && Sliding.alone
    layer.enabled: !direct
    layer.live: current

    // Once the rest of what it is bound to has followed `showing`.
    onReadyChanged: Qt.callLater(arrive)
    onLateChanged: arrive()
    onDirectChanged: {
        if (direct)
            pictured = false;
    }
    onShownChanged: {
        if (arrived && !shown)
            Qt.callLater(leave);
    }
    onSettled: Qt.callLater(passage.tidy)
    Component.onCompleted: Qt.callLater(arrive)

    Connections {
        target: root.Window.window
        enabled: root.current && root.layer.enabled && !root.pictured

        // What changes from now on is for the next frame.
        function onAfterAnimating(): void {
            root.pictured = true;
        }
    }

    Timer {
        interval: root.patience
        running: root.patience > 0 && root.current && !root.ready
        onTriggered: root.late = true
    }
}
