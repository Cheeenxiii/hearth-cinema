pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design

// What the buttons do now, at the bottom right.
Row {
    id: root

    required property Metrics metrics
    // Empty for a button that does nothing, or needs no word.
    required property string accept
    required property string back

    anchors.right: parent.right
    anchors.rightMargin: metrics.marginX
    anchors.bottom: parent.bottom
    anchors.bottomMargin: metrics.marginBottom
    spacing: metrics.hintGap

    component Hint: Row {
        id: hint

        required property string glyph
        required property string label

        visible: label !== ""
        spacing: root.metrics.hintGlyphGap

        ButtonGlyph {
            name: hint.glyph
            size: root.metrics.glyphSize
            color: Tokens.textPrimary
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: hint.label
            color: Tokens.textPrimary
            font.family: Tokens.fontFamily
            font.weight: Tokens.fontWeight
            font.pixelSize: root.metrics.labelSize
        }
    }

    Hint {
        glyph: "xbox_button_b"
        label: root.back
    }

    Hint {
        glyph: "xbox_button_a"
        label: root.accept
    }
}
