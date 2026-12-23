import QtQuick
import Hearth.Design

// What a Passage shows. Once another takes its place it is a still picture:
// what it was bound to is already about the other.
Fading {
    id: root

    required property int index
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

    function arrive() {
        if (current && (ready || late))
            passage.front = this;
    }

    anchors.fill: parent
    z: number
    shown: passage !== null && passage.front === this
    covered: passage !== null && passage.covers
    leaving: covered ? Tokens.durationSlow : Tokens.durationFast
    layer.enabled: true
    layer.live: current

    onReadyChanged: arrive()
    onLateChanged: arrive()
    onCurrentChanged: {
        if (!current && !shown && opacity === 0)
            passage.remove(index);
    }
    onFaded: passage.remove(index)
    Component.onCompleted: arrive()

    Timer {
        interval: root.patience
        running: root.patience > 0 && root.current && !root.ready
        onTriggered: root.late = true
    }
}
