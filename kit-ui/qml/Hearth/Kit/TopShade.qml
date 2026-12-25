import QtQuick
import Hearth.Design
import Hearth.Kit

// Under the entries at the top of a page that scrolls, and under the bar of the
// system, so that what goes by is not read there.
Rectangle {
    required property Metrics metrics
    // How far down the page is.
    required property real scrolled

    x: -SafeArea.left
    y: -SafeArea.top
    width: parent.width + SafeArea.left + SafeArea.right
    height: 150 * metrics.unit + SafeArea.top
    opacity: Math.min(1, scrolled / height)
    gradient: Gradient {
        GradientStop {
            position: 0.6
            color: Qt.alpha(Tokens.bgBase, 0.9)
        }
        GradientStop {
            position: 1
            color: Qt.alpha(Tokens.bgBase, 0)
        }
    }
}
