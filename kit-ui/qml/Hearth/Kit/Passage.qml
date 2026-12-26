import QtQuick
import Hearth.Kit

// Shows one Scene at a time. When `showing` changes, the next one comes in once
// it is ready, over the one before.
Item {
    id: root

    // Names what is shown; empty for nothing.
    required property string showing
    // The Scene of each.
    default property alias delegate: scenes.delegate
    // Each scene hides the whole of those under it, which stay there until it is
    // wholly there.
    property bool covers: false
    // How deep what it names is. What is deeper is over the rest, and what comes last
    // over what is as deep.
    property var depthOf: showing => 0

    // The scene of `showing`.
    property int current: 0
    // The one on the screen, which waits for that.
    property Fading front: null
    property int frontNumber: 0
    property string frontShowing
    // It is wholly there: with `covers`, nothing under it can be seen.
    readonly property bool whole: front !== null && front.whole

    property string followed

    // The scene that was current still has all of its content.
    signal leaving

    function follow() {
        if (showing === followed)
            return;
        leaving();
        current++;
        followed = showing;
        if (showing === "")
            front = null;
        else
            entries.append({
                number: current,
                depth: depthOf(showing),
                showing: showing
            });
        // One that did not arrive is not waited for any more.
        Qt.callLater(tidy);
    }

    // Removes the scenes that can no longer be seen.
    function tidy() {
        // The one over all the others that hides what is under it.
        let cover = -1;
        for (let index = 0; covers && index < entries.count; index++) {
            const scene = scenes.itemAt(index) as Fading;
            if (scene.shown && scene.whole && (cover < 0 || scene.z >= scenes.itemAt(cover).z))
                cover = index;
        }
        const depth = cover < 0 ? 0 : scenes.itemAt(cover).z;
        for (let index = entries.count - 1; index >= 0; index--) {
            const scene = scenes.itemAt(index) as Fading;
            const hidden = scene.z < depth || scene.z === depth && index < cover;
            const gone = !scene.shown && scene.opacity === 0;
            if (entries.get(index).number !== current && (hidden || gone))
                entries.remove(index);
        }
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
