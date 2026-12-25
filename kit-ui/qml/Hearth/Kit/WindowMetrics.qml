import Hearth.Design

// The sizes of a window of any shape. Upright, as a phone or a tablet that one
// holds, its width makes them, and they stay large enough to read and to touch.
Metrics {
    required property real viewWidth

    readonly property bool upright: viewHeight > viewWidth
    // The least of them, for a page that has the room for it.
    property real least: upright ? 0.47 : 0
    readonly property real scaled: Math.max(least, upright ? viewWidth / 1333 : viewHeight / 1080)

    uiScale: scaled * 1080 / Math.max(1, viewHeight)
}
