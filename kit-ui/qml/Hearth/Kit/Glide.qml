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
    // It has hit the end of the view, which is there.
    property bool back: false
    property real end: 0
    // The finger that is on the view stopped it.
    property bool caught: false
    // The finger that left the view is one of ours, not a mouse.
    property bool left: false

    readonly property Fling fling: Fling {}

    // The view stays where it is.
    function halt(): void {
        stop();
        if (back)
            place(end);
        back = false;
    }

    function place(to: real): void {
        if (across)
            view.contentX = to;
        else
            view.contentY = to;
    }

    function start(across: bool): void {
        root.across = across;
        left = Touch.used;
        const pulled = across ? view.horizontalOvershoot : view.verticalOvershoot;
        if (!left || pulled !== 0)
            return;
        const speed = Touch.speed();
        gone = 0;
        // The content goes the other way than what is seen of it.
        if (fling.start(-(across ? speed.x : speed.y)))
            restart();
    }

    onTriggered: {
        const way = fling.next();
        if (back) {
            // Seen by `Stretch`.
            place(end + way);
        } else {
            const ratio = view.Screen.devicePixelRatio;
            const now = Math.round(way * ratio) / ratio;
            place((across ? view.contentX : view.contentY) + now - gone);
            gone = now;
            const over = across ? view.horizontalOvershoot : view.verticalOvershoot;
            if (over !== 0) {
                // A view that stops at its bounds tells the bound already.
                const stops = view.boundsMovement === Flickable.StopAtBounds;
                end = (across ? view.contentX : view.contentY) - (stops ? 0 : over);
                back = true;
                if (stops)
                    fling.hit();
                else
                    halt();
            }
        }
        if (fling.isOver())
            halt();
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
            const lost = Math.sign(travel) * Math.max(0, Math.abs(travel) - waited);
            root.place((root.across ? root.view.contentX : root.view.contentY) - lost);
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
            root.caught = root.running && !root.back && root.view.contains(root.view.mapFromItem(null, x, y));
            if (root.back)
                root.halt();
            if (!root.caught)
                return;
            root.stop();
            const speed = -Math.sign(root.gone) * 1000;
            root.view.flick(root.across ? speed : 0, root.across ? 0 : speed);
        }

        // The view follows the focus again.
        function onUsedChanged(): void {
            if (!Touch.used)
                root.halt();
        }
    }
}
