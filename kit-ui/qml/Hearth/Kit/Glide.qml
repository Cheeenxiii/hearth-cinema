import QtQuick
import Hearth.Kit

// Has a view follow the finger, and go on alone after it, as those of Android.
// The view keeps what it does with a finger that is on it; its own way of going on
// starts at half of the speed of the finger and brakes at once. A view goes one way.
FrameAnimation {
    id: root

    required property Flickable view

    property bool across: false
    // How far it went already, in whole pixels of the screen.
    property real gone: 0
    // The finger that is on the view stopped it.
    property bool caught: false
    // The finger that left the view is one of ours, not a mouse.
    property bool left: false

    readonly property Fling fling: Fling {}

    function move(way: real): void {
        if (across)
            view.contentX += way;
        else
            view.contentY += way;
    }

    function overshoot(): real {
        return across ? view.horizontalOvershoot : view.verticalOvershoot;
    }

    function start(across: bool): void {
        root.across = across;
        left = Touch.used;
        if (!left || overshoot() !== 0)
            return;
        const speed = Touch.speed();
        gone = 0;
        // The content goes the other way than what is seen of it.
        if (fling.start(-(across ? speed.x : speed.y)))
            restart();
    }

    onTriggered: {
        const ratio = view.Screen.devicePixelRatio;
        const place = Math.round(fling.next() * ratio) / ratio;
        move(place - gone);
        gone = place;
        const over = overshoot();
        // A view that stops at its bounds only counts what is over them.
        if (over !== 0)
            move(view.boundsMovement === Flickable.StopAtBounds ? 0 : -over);
        if (over !== 0 || fling.isOver())
            stop();
    }

    readonly property Connections ofView: Connections {
        target: root.view

        // The view waits for the finger to go some way, and forgets all of it.
        function onDragStarted(): void {
            if (!Touch.used)
                return;
            root.across = root.view.draggingHorizontally;
            const travel = root.across ? Touch.travel().x : Touch.travel().y;
            const waited = root.caught ? 0 : Application.styleHints.startDragDistance;
            root.move(-Math.sign(travel) * Math.max(0, Math.abs(travel) - waited));
        }

        function onDraggingHorizontallyChanged(): void {
            if (!root.view.draggingHorizontally)
                root.start(true);
        }

        function onDraggingVerticallyChanged(): void {
            if (!root.view.draggingVertically)
                root.start(false);
        }

        function onFlickStarted(): void {
            if (!root.left)
                return;
            root.left = false;
            root.view.cancelFlick();
            root.view.returnToBounds();
        }
    }

    readonly property Connections ofTouch: Connections {
        target: Touch

        // The view then takes the finger at once, and nothing in it is tapped, as
        // when it goes on by itself.
        function onPressed(x: real, y: real): void {
            root.left = false;
            root.caught = root.running && root.view.contains(root.view.mapFromItem(null, x, y));
            if (!root.caught)
                return;
            root.stop();
            const speed = -Math.sign(root.gone) * 1000;
            root.view.flick(root.across ? speed : 0, root.across ? 0 : speed);
        }

        // The view follows the focus again.
        function onUsedChanged(): void {
            if (!Touch.used)
                root.stop();
        }
    }
}
