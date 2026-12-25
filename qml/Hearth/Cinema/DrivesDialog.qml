import QtQuick
import Hearth.Design
import Hearth.Cinema

// Asks whether the application may read the drive that was plugged in.
DialogLayer {
    id: root

    required property Browser browser

    metrics: Metrics {
        viewHeight: root.height
        uiScale: 1
    }
    shown: browser.asksForDrives
    active: shown

    UiText {
        width: parent.width
        wrapMode: Text.WordWrap
        text: qsTr("Show the videos of this USB drive?")
        metrics: root.metrics
        textStyle: UiText.Heading
    }

    UiText {
        width: parent.width
        wrapMode: Text.WordWrap
        text: qsTr("Then allow Hearth Cinema to access files, in the settings of your television.")
        color: Tokens.textSecondary
        metrics: root.metrics
        textStyle: UiText.Body
    }

    DialogButtons {
        id: buttons

        width: parent.width
        metrics: root.metrics
        labels: [qsTr("Not now"),
            //: Lets the application read the drive.
            qsTr("Allow")]
        focusIndex: root.browser.drivesAgreed ? 1 : 0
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
