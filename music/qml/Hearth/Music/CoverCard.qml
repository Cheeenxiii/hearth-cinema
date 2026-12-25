import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// An album, an artist or a playlist by a cover, and what is written under it.
Item {
    id: root

    required property Metrics metrics
    // The address of the cover, without the width; empty for none.
    property string cover
    // A playlist has those of several albums.
    property list<string> covers: cover !== "" ? [cover] : []
    required property string title
    property string subtitle
    required property bool focused
    // Artists are round.
    property bool round: false

    readonly property bool lit: focused && !Touch.used

    // A finger touched it, or stayed on it.
    signal chosen
    signal held

    implicitHeight: width + metrics.space3 + 2 * metrics.captionLine

    Tap {
        onTapped: root.chosen()
        onLongPressed: root.held()
    }

    Item {
        id: picture

        width: root.width
        height: width
        transform: Lift {
            target: picture
            focused: root.lit
            focusScale: Tokens.tileFocusScale
        }

        Mosaic {
            anchors.fill: parent
            metrics: root.metrics
            covers: root.covers
            radius: root.round ? width / 2 : root.metrics.radiusMedium
        }

        FocusRing {
            visible: root.lit
            metrics: root.metrics
            targetRadius: root.round ? picture.width / 2 : root.metrics.radiusMedium
        }
    }

    Column {
        anchors.top: picture.bottom
        anchors.topMargin: root.metrics.space3
        width: parent.width

        Line {
            color: root.lit ? Tokens.textPrimary : Tokens.textSecondary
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
