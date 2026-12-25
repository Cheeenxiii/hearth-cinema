import QtQuick
import Hearth.Cinema
import Hearth.Kit

// Asks from where to go on, when the viewer went on both here and elsewhere.
QuestionDialog {
    id: root

    required property Browser browser

    // Kept while the dialog fades out.
    property list<string> places: ["", ""]

    shown: browser.places.length > 0
    onShownChanged: if (shown)
        places = browser.places
    stacked: true
    title: qsTr("Where do you want to resume?")
    details: qsTr("You have watched this on another device too.")
    answers: [qsTr("Cancel"),
        //: %1 is a place in a film, such as 45:10.
        qsTr("At %1, on this device").arg(places[0]),
        places[1] === "" ? qsTr("From the start") :
        //: %1 is a place in a film, such as 45:10.
        qsTr("At %1, on another device").arg(places[1])]
    focusIndex: browser.placeAnswer
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
