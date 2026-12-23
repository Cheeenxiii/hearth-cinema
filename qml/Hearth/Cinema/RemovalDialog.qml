import QtQuick
import Hearth.Design
import Hearth.Cinema

// Asks whether copies are to be removed from the console.
DialogLayer {
    id: root

    required property Browser browser
    // Whether they are episodes of a series.
    required property bool ofSeries

    // Kept while the dialog fades out.
    property int count: 0

    shown: browser.removing > 0
    active: shown
    onShownChanged: if (shown)
        count = browser.removing

    UiText {
        width: parent.width
        wrapMode: Text.WordWrap
        text: root.ofSeries ? qsTr("Remove the download of %n episode(s)?", "", root.count) : qsTr("Remove the download of this film?")
        metrics: root.metrics
        textStyle: UiText.Heading
    }

    UiText {
        width: parent.width
        wrapMode: Text.WordWrap
        text: qsTr("To watch away from home, download again.")
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Body
    }

    DialogButtons {
        width: parent.width
        metrics: root.metrics
        labels: [
            //: Leaves the download where it is.
            qsTr("Keep"),
            //: Removes the download.
            qsTr("Remove")]
        focusIndex: root.browser.removalAgreed ? 1 : 0
    }

    hints: [
        {
            button: HintBar.Back,
            label: qsTr("Back")
        },
        {
            button: HintBar.Accept,
            label: qsTr("Select")
        }
    ]
}
