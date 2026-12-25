import QtQuick
import Hearth.Design
import Hearth.Kit

// An album or an artist by a cover, and what is written under it.
Item {
    id: root

    required property Metrics metrics
    // The address of the cover, without the width; empty for none.
    required property string cover
    required property string title
    property string subtitle
    required property bool focused
    // Artists are round.
    property bool round: false

    implicitHeight: width + metrics.space3 + 2 * metrics.captionLine

    Item {
        id: picture

        width: root.width
        height: width
        transform: Lift {
            target: picture
            focused: root.focused
            focusScale: Tokens.tileFocusScale
        }

        CardPicture {
            id: cover

            anchors.fill: parent
            metrics: root.metrics
            address: root.cover
            radius: root.round ? width / 2 : root.metrics.radiusMedium

            NoCover {
                visible: root.cover === "" || cover.status === Image.Error
            }
        }

        FocusRing {
            visible: root.focused
            metrics: root.metrics
            targetRadius: root.round ? picture.width / 2 : root.metrics.radiusMedium
        }
    }

    Column {
        anchors.top: picture.bottom
        anchors.topMargin: root.metrics.space3
        width: parent.width

        Line {
            color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
            text: root.title
        }

        Line {
            color: Tokens.textTertiary
            text: root.subtitle
        }
    }

    component Line: UiText {
        width: root.width
        metrics: root.metrics
        textStyle: UiText.Caption
        elide: Text.ElideRight
        horizontalAlignment: root.round ? Text.AlignHCenter : Text.AlignLeft
    }
}
