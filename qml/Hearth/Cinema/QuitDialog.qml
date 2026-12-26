import QtQuick
import Hearth.Cinema
import Hearth.Kit

// Asks whether the application is to close.
QuestionDialog {
    required property Browser browser

    shown: browser.quitting
    title: qsTr("Quit Hearth Cinema?")
    details: qsTr("Your place in each video is kept.")
    answers: [qsTr("Cancel"), qsTr("Quit")]
    focusIndex: browser.quitAgreed ? 1 : 0
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
