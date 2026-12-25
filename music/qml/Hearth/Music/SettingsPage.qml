import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

Item {
    id: root

    required property Music music
    required property Metrics metrics

    readonly property var server: music.server

    function details(): string {
        if (server.kind === undefined)
            return qsTr("Navidrome, Jellyfin or another music server, on a computer of your home or elsewhere.");
        switch (server.trouble) {
        case undefined:
            //: %1 is an account, and %2 the address of a server.
            return qsTr("Signed in as %1, at %2.").arg(server.name).arg(server.address);
        case "refused":
            return qsTr("The music server asks you to sign in again.");
        case "untrusted":
            return qsTr("The certificate of this server cannot be trusted.");
        default:
            return qsTr("The music server isn't answering.") + "\n" + server.address;
        }
    }

    UiText {
        x: root.metrics.marginX
        y: root.metrics.marginTop
        height: 72 * root.metrics.unit
        verticalAlignment: Text.AlignVCenter
        metrics: root.metrics
        textStyle: UiText.Title
        text: qsTr("Settings")
    }

    Column {
        x: root.metrics.marginX
        y: root.metrics.contentTop
        width: Math.min(1290 * root.metrics.unit, root.width - 2 * x)
        spacing: root.metrics.space2

        SettingRow {
            width: parent.width
            metrics: root.metrics
            label: qsTr("Music server")
            //: No server is linked yet.
            value: root.server.kind ?? qsTr("Link")
            focused: root.music.question === Playing.Nothing
        }

        UiText {
            x: root.metrics.rowPadding
            width: parent.width - 2 * x
            wrapMode: Text.Wrap
            metrics: root.metrics
            textStyle: UiText.Label
            color: Tokens.textSecondary
            text: root.details()
        }
    }
}
