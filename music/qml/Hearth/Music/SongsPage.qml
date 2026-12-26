pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Music

// Songs that go together, and what can be done with them.
ItemPage {
    id: root

    required property Music music

    readonly property var browse: music.browse
    // Said of all of them once they are here, in the gender of what holds them.
    required property string downloaded

    // By their `Browse.Spot`, with what a finger touches.
    readonly property var buttons: {
        const all = [
            {
                spot: Browse.Listen,
                touched: Touching.Listen,
                icon: Icons.path("play"),
                label: qsTr("Listen")
            },
            {
                spot: Browse.Shuffle,
                touched: Touching.Mix,
                icon: KitIcons.path("shuffle"),
                label: qsTr("Shuffle")
            },
            {
                spot: Browse.Download,
                touched: Touching.Download,
                icon: Icons.path(downloadIcon()),
                label: downloadLabel(),
                progress: [Browse.Waiting, Browse.Copying].includes(browse.state) ? browse.progress : undefined
            },
            {
                spot: Browse.More,
                touched: Touching.More,
                icon: KitIcons.path("dots-three"),
                //: Opens what else can be done with an album.
                label: qsTr("More")
            }
        ];
        return all.filter(action => action.spot !== Browse.Download || browse.downloadable === true);
    }

    // The name under it tells the state, rather than what it does.
    function downloadIcon(): string {
        switch (browse.state) {
        case Browse.Absent:
            return "download-simple";
        case Browse.Done:
            return "check";
        default:
            return "x";
        }
    }

    function downloadLabel(): string {
        switch (browse.state) {
        case Browse.Absent:
            //: Copies songs from the server, to listen to them without it.
            return qsTr("Download");
        case Browse.Waiting:
            //: Said of a download that has not started.
            return qsTr("Waiting");
        case Browse.Copying:
            //: How much of an album is downloaded.
            return qsTr("%1%").arg(Math.floor(browse.progress * 100));
        case Browse.Done:
            return downloaded;
        default:
            return qsTr("Cancel");
        }
    }

    // What is in the way of a download.
    function trouble(): string {
        switch (browse.state) {
        case Browse.NoRoom:
            //: Said of a download.
            return qsTr("Not enough space");
        case Browse.Refused:
            //: Said of a download that the server does not let the listener have.
            return qsTr("Not allowed by your server");
        case Browse.Gone:
            //: Said of a download that the server has no more.
            return qsTr("No longer available");
        default:
            return "";
        }
    }

    icon: "music-notes"
    actions: buttons
    action: buttons.findIndex(button => button.spot === browse.spot)
    onActions: browse.spot !== Browse.Song
    place: browse.place ?? 0
    lineHeight: Math.max(metrics.rowHeight, metrics.touchTarget)
    onChosen: index => music.touch(buttons[index].touched, 0, 0)
}
