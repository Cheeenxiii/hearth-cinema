import QtQuick
import Hearth.Cinema
import Hearth.Design
import Hearth.Kit

// Asks whether the application may read the drive that was plugged in.
QuestionDialog {
    id: root

    required property Browser browser

    metrics: WindowMetrics {
        viewWidth: root.width
        viewHeight: root.height
    }
    shown: browser.asksForDrives
    title: qsTr("Show the videos of this USB drive?")
    details: qsTr("Then allow Hearth Cinema to access files, in the settings of your television.")
    answers: [qsTr("Not now"),
        //: Lets the application read the drive.
        qsTr("Allow")]
    focusIndex: browser.drivesAgreed ? 1 : 0
    touch: Touch.used
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
