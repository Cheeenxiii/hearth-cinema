import QtQuick

// What a finger pulls further than its end stretches, as everywhere on Android,
// and comes back. It goes on the content of a view that has
// `DragOverBounds` and whose movement stops at the bounds.
Scale {
    id: root

    required property Flickable view

    function stretched(overshoot: real, length: real): real {
        return length > 0 ? 1 + 0.08 * (1 - Math.exp(-8 * Math.abs(overshoot) / length)) : 1;
    }

    // The side that is pulled stays where it is.
    origin.x: view.contentX + (view.horizontalOvershoot > 0 ? view.width : 0)
    origin.y: view.contentY + (view.verticalOvershoot > 0 ? view.height : 0)
    xScale: stretched(view.horizontalOvershoot, view.width)
    yScale: stretched(view.verticalOvershoot, view.height)
}
