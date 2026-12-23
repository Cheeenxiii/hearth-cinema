import QtQuick
import Hearth.Design

// The logo of a title, or its name when it has none.
Item {
    id: root

    // As Browser.titleAt() describes it.
    required property var title
    required property real logoWidth
    required property real logoHeight
    required property Metrics metrics

    readonly property bool ready: logo.status !== Image.Loading
    readonly property bool hasLogo: logo.status === Image.Ready || logo.status === Image.Loading

    implicitHeight: hasLogo ? logoHeight : name.height

    Image {
        id: logo

        width: root.logoWidth
        height: root.logoHeight
        source: root.title.logo && width > 0 ? root.title.logo + Math.ceil(width * Screen.devicePixelRatio) : ""
        fillMode: Image.PreserveAspectFit
        horizontalAlignment: Image.AlignLeft
        verticalAlignment: Image.AlignBottom
        opacity: status === Image.Ready ? 1 : 0

        // Only when the rest is already there.
        Behavior on opacity {
            enabled: logo.visible

            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    UiText {
        id: name

        width: root.width
        // Not for the time that the logo takes.
        visible: !root.hasLogo
        text: root.title.name ?? ""
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        metrics: root.metrics
        textStyle: UiText.Display
    }
}
