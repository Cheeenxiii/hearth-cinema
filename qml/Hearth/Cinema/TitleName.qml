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
    }

    Text {
        id: name

        width: root.width
        // Not for the time that the logo takes.
        visible: !root.hasLogo
        text: root.title.name ?? ""
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        color: Tokens.textPrimary
        font.family: Tokens.fontFamily
        font.weight: Tokens.fontWeight
        font.pixelSize: root.metrics.displaySize
        lineHeightMode: Text.FixedHeight
        lineHeight: root.metrics.displayLine
    }
}
