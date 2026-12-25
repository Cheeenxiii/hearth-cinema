import QtQuick
import Hearth.Design
import Hearth.Kit

// Under the entries at the top of a page that scrolls, and under the bar of the
// system, so that what goes by is not read there.
Rectangle {
    id: root

    required property Metrics metrics
    // How far down the page is.
    required property real scrolled

    x: -SafeArea.left
    y: -SafeArea.top
    width: parent.width + SafeArea.left + SafeArea.right
    height: 220 * metrics.unit + SafeArea.top
    opacity: Math.min(1, scrolled / height)
    gradient: Gradient {
        GradientStop {
            // Under the entries.
            position: 1 - 100 * root.metrics.unit / root.height
            color: Tokens.bgBase
        }
        GradientStop {
            position: 1
            color: Qt.alpha(Tokens.bgBase, 0)
        }
    }
}
