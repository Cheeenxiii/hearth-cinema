import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// In place of the home when there is nothing to play.
Column {
    id: root

    required property Music music
    required property Metrics metrics

    readonly property var server: music.server

    function title(): string {
        if (server.trouble === "refused")
            return qsTr("The music server asks you to sign in again.");
        if (server.trouble !== undefined)
            return qsTr("The music server isn't answering.");
        return qsTr("There is no music here yet.");
    }

    function help(): string {
        if (server.trouble !== undefined)
            return qsTr("You can also plug in a USB drive with your music.");
        if (server.kind !== undefined)
            return qsTr("Your server has none. You can also plug in a USB drive with your music.");
        return qsTr("Plug in a USB drive with your music, or link your Navidrome or Jellyfin server.");
    }

    spacing: metrics.space4

    PathShape {
        anchors.horizontalCenter: parent.horizontalCenter
        path: KitIcons.path("music-notes")
        drawingSize: Icons.viewBoxSize
        size: root.metrics.emptyStateIcon
        color: Tokens.textTertiary
    }

    UiText {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        metrics: root.metrics
        textStyle: UiText.Title
        text: root.title()
    }

    UiText {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        metrics: root.metrics
        color: Tokens.textSecondary
        text: root.help()
    }

    PillButton {
        anchors.horizontalCenter: parent.horizontalCenter
        metrics: root.metrics
        focused: !root.music.browse.inMenu
        text: {
            if (root.server.kind === undefined)
                return qsTr("Link a music server");
            return root.server.trouble === "refused" ? qsTr("Sign in") : qsTr("Try again");
        }
    }
}
