import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Asks for what the listener's server needs.
Item {
    id: root

    required property Music music
    required property Metrics metrics

    readonly property var view: music.asking

    function title(): string {
        switch (view.question) {
        case "address":
            return qsTr("What is the address of your server?");
        case "name":
            return qsTr("What is the name of your account?");
        case "password":
            return qsTr("What is the password?");
        default:
            return "";
        }
    }

    function help(): string {
        switch (view.question) {
        case "address":
            return qsTr("Navidrome, Jellyfin or another music server, such as 192.168.1.5 or music.example.org");
        case "name":
            //: %1 is the kind of the server: "Navidrome".
            return qsTr("The one you use on %1.").arg(view.server);
        default:
            return "";
        }
    }

    function trouble(): string {
        switch (view.trouble) {
        case "unreachable":
            return qsTr("Nothing answers at this address.");
        case "untrusted":
            return qsTr("The certificate of this server cannot be trusted.");
        case "starting":
            return qsTr("The server is starting. Try again in a moment.");
        case "no-server":
            return qsTr("There is no music server at this address.");
        case "refused":
            return qsTr("The name or the password is wrong.");
        case "forbidden":
        case "no-tokens":
            return qsTr("The server doesn't let applications in with this account.");
        case "failed":
            return qsTr("Something went wrong on the server. Try again.");
        default:
            return "";
        }
    }

    TypingView {
        id: typing

        anchors.fill: parent
        metrics: root.metrics
        entry: root.music.textEntry
        buttonLabels: root.music.buttonLabels
        title: root.title()
        trouble: root.trouble()
        help: root.help()
        pending: qsTr("Connecting…")
        waiting: root.view.waiting === true
    }

    Connections {
        target: root.music

        function onNudged(direction) {
            typing.nudge(direction);
        }
    }
}
