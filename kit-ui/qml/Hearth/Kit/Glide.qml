import QtQml
import QtQuick

// Has a view go on as far as those of Android once a finger lets it go: the
// brake of Qt is the same at any speed, too soft after a slow finger and too
// strong after a fast one.
Connections {
    id: root

    required property Flickable view

    // From `OverScroller` of Android, in pixels of 1/160 inch: how far a view
    // goes at the speed where the exponent does not matter, and the exponent.
    readonly property real reach: 0.015 * 9.80665 * 39.37 * 160 * 0.84
    readonly property real exponent: {
        const rate = Math.log(0.78) / Math.log(0.9);
        return rate / (rate - 1);
    }

    function distance(speed: real): real {
        return reach * Math.pow(0.35 * speed / reach, exponent);
    }

    target: view
    Component.onCompleted: view.maximumFlickVelocity = 8000

    // Qt has already started it, at the right speed.
    function onFlickStarted(): void {
        // Past its end, it only comes back.
        if (view.horizontalOvershoot !== 0 || view.verticalOvershoot !== 0)
            return;
        const speed = Math.min(Math.hypot(view.horizontalVelocity, view.verticalVelocity), view.maximumFlickVelocity);
        view.flickDeceleration = speed * speed / (2 * distance(speed));
        view.flick(-view.horizontalVelocity, -view.verticalVelocity);
    }
}
