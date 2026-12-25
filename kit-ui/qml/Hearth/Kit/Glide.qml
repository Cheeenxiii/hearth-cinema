import QtQml
import QtQuick

// Has a view go on as far as those of Android once a finger lets it go: Qt has
// one brake for all speeds, too soft for nearly all of them, and a low top speed.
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

    // Of Android at 2500 pixels a second, for a list that stops on its entries:
    // it chooses where before it tells that it goes.
    readonly property real usualBrake: 3300

    target: view
    Component.onCompleted: {
        view.maximumFlickVelocity = 8000;
        view.flickDeceleration = usualBrake;
    }

    // Qt has already started it, at the right speed.
    function onFlickStarted(): void {
        const speed = Math.min(Math.hypot(view.horizontalVelocity, view.verticalVelocity), view.maximumFlickVelocity);
        // One that is past its end is on its way back.
        if (speed === 0 || view.horizontalOvershoot !== 0 || view.verticalOvershoot !== 0)
            return;
        view.flickDeceleration = speed * speed / (2 * distance(speed));
        view.flick(-view.horizontalVelocity, -view.verticalVelocity);
        view.flickDeceleration = usualBrake;
    }
}
