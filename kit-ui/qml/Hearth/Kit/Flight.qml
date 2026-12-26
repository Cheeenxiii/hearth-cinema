pragma Singleton

import QtQml

// How far something goes on Android once a finger lets it go: `OverScroller`, in
// pixels of 1/160 inch.
QtObject {
    // The way at the speed where the exponent does not matter.
    readonly property real reach: 0.015 * 9.80665 * 39.37 * 160 * 0.84
    readonly property real exponent: {
        const rate = Math.log(0.78) / Math.log(0.9);
        return rate / (rate - 1);
    }

    // At a speed in pixels a second.
    function distance(speed: real): real {
        return reach * Math.pow(0.35 * speed / reach, exponent);
    }
}
