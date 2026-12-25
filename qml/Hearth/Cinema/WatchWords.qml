pragma Singleton

import QtQuick

// What starts a title, or goes on with it.
QtObject {
    // As Browser.openedTitle() describes it.
    function action(title: var): string {
        const goesOn = title.progress > 0;
        if (title.season === undefined)
            return goesOn ? qsTr("Resume") : qsTr("Watch");
        //: The season and the episode of a series.
        const place = qsTr("S%1 E%2").arg(title.season).arg(title.episode);
        //: %1 is an episode, such as S1 E2, that the viewer has started.
        return (goesOn ? qsTr("Resume %1") :
            //: %1 is an episode, such as S1 E2.
            qsTr("Watch %1")).arg(place);
    }
}
