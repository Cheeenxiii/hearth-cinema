import QtQuick
import Hearth.Design
import Hearth.Cinema

// Asks whether copies are to be removed.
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
        id: buttons

        width: parent.width
        metrics: root.metrics
        labels: [qsTr("Cancel"),
            //: Removes the download.
            qsTr("Remove")]
        focusIndex: root.browser.removalAgreed ? 1 : 0
    }

    hints: {
        const back = {
            button: HintBar.Back,
            label: buttons.labels[0]
        };
        // A on the first button does the same as B.
        return buttons.focusIndex === 0 ? [back] : [back,
            {
                button: HintBar.Accept,
                label: buttons.labels[buttons.focusIndex]
            }
        ];
    }
}
