import QtQuick
import Hearth.Kit
import Hearth.Cinema

// The menu of what an upright window has no room for on the page of a title.
QuestionDialog {
    id: root

    required property Browser browser
    // As Browser.openedTitle() describes it.
    required property var about

    // Kept while the dialog fades out.
    property list<int> actions: []
    property string name: ""

    shown: browser.further >= 0
    onShownChanged: {
        if (!shown)
            return;
        actions = browser.furtherActions();
        name = about.name ?? "";
    }
    stacked: true
    title: name
    details: ""
    answers: [qsTr("Close"), ...actions.map(action => WatchWords.further(action))]
    focusIndex: Math.max(0, browser.further)
    onTapped: answer => browser.touch(Browse.FurtherAction, 0, answer)
}
