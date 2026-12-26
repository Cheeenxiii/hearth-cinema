pragma Singleton

import QtQml
import Hearth.Kit

// What the settings say of the updates.
QtObject {
    function state(): string {
        switch (Updates.stage) {
        case Updating.Downloading:
            //: %1 is how much of the update is downloaded.
            return qsTr("%1 %").arg(Math.floor(Updates.progress * 100));
        case Updating.Ready:
            return qsTr("Ready to install");
        default:
            return Updates.newer !== "" ? qsTr("New version") :
            //: %1 is the number of the version.
            qsTr("Version %1").arg(Updates.version);
        }
    }

    // Under the state, which tells the version when there is no other.
    function details(): string {
        return Updates.newer === "" ? "" :
        //: %1 is the number of the version.
        qsTr("You have version %1.").arg(Updates.version);
    }
}
