import QtQuick
import Hearth.Cinema
import Hearth.Kit

// Asks whether copies are to be removed.
QuestionDialog {
    required property Browser browser
    // Whether they are episodes of a series.
    required property bool ofSeries

    // Kept while the dialog fades out.
    property int count: 0

    shown: browser.removing > 0
    onShownChanged: if (shown)
        count = browser.removing
    title: ofSeries ? qsTr("Remove the download of %n episode(s)?", "", count) : qsTr("Remove the download of this film?")
    details: qsTr("To watch away from home, download again.")
    answers: [qsTr("Cancel"),
        //: Removes the download.
        qsTr("Remove")]
    focusIndex: browser.removalAgreed ? 1 : 0
    touch: Touch.used
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
