import Hearth.Design

// The sizes of a window of any shape. Upright, as a phone or a tablet that one
// holds, its width makes them. They stay large enough to read and to touch.
Metrics {
    required property real viewWidth

    readonly property bool upright: viewHeight > viewWidth
    readonly property real scaled: Math.max(0.47, upright ? viewWidth / 1333 : viewHeight / 1080)

    uiScale: scaled * 1080 / viewHeight
}
