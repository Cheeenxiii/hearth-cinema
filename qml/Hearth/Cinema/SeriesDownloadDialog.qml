import QtQuick
import Hearth.Cinema
import Hearth.Kit

// Asks before all the episodes of a series are downloaded.
QuestionDialog {
    id: root

    required property Browser browser

    // Kept while the dialog fades out.
    property real size: 0

    shown: browser.asksForSeries
    onShownChanged: if (shown)
        size = browser.seriesSize
    title: qsTr("Download the whole series?")
    //: How much room the episodes of a series take.
    details: size > 0 ? qsTr("%1 on this device.").arg(Qt.locale().formattedDataSize(size, 1, Locale.DataSizeSIFormat)) : ""
    answers: [qsTr("Cancel"), qsTr("Download")]
    focusIndex: browser.seriesAgreed ? 1 : 0
    onTapped: answer => browser.touch(Browse.Answer, 0, answer)
}
