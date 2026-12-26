import Hearth.Design
import Hearth.Kit

// The sizes of a window of any shape. Upright, as a phone or a tablet that one
// holds, its width makes them, and they stay large enough to read and to touch.
Metrics {
    required property real viewWidth

    readonly property bool upright: viewHeight > viewWidth
    // The least of them, for a page that has the room for it.
    property real least: upright ? 0.47 : 0
    readonly property real scaled: Math.max(least, upright ? viewWidth / 1333 : viewHeight / 1080)

    // The least height of what a finger presses, which Android gives too: what is
    // lower in a small window grows to it, or reaches as far around itself. One
    // looks at a window that lies down from further, unless a finger is on it.
    readonly property real leastTouch: upright || Touch.used ? 48 : 0

    function touchReach(height: real): real {
        return Math.max(0, (leastTouch - height) / 2);
    }

    // Where a line of a list starts and ends. The words of an upright window are on
    // its margins, and the frame of the focus goes a little over them.
    readonly property real lineX: upright ? marginX - rowPadding : marginX

    // What a finger needs to touch one thing and not the next, whatever the window.
    readonly property real touchTarget: 48

    uiScale: scaled * 1080 / Math.max(1, viewHeight)

    // The width of the cards of a row, as near to `wanted` as it can be while the
    // edge of an upright window cuts the last one through its middle part: one that
    // ends near the edge seems to have lost its margin, and hides that others follow.
    function rowCardWidth(wanted: real): real {
        if (!upright)
            return wanted;
        const room = viewWidth - marginX;
        const whole = Math.floor((room + homeTileGap) / (wanted + homeTileGap));
        const showing = (cards, part) => (room - cards * homeTileGap) / (cards + part);
        const cut = (room - whole * (wanted + homeTileGap)) / wanted;
        if (cut >= 0.3 && cut <= 0.7)
            return wanted;
        const wider = showing(cut < 0.3 ? whole - 1 : whole, 0.7);
        const narrower = showing(cut < 0.3 ? whole : whole + 1, 0.3);
        return wider / wanted < wanted / narrower ? wider : narrower;
    }
}
