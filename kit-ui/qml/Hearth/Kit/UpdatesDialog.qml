pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit

// The updates of the application: the newer version, how it is installed, and
// whether the application looks for one by itself.
QuestionDialog {
    id: root

    // The name of the application.
    required property string application

    readonly property string act: {
        switch (Updates.stage) {
        case Updating.Available:
            return Updates.page === "" ? qsTr("Update") : "";
        case Updating.Ready:
            return qsTr("Update");
        case Updating.Downloading:
            //: Gives the download up.
            return qsTr("Cancel");
        case Updating.Barred:
            //: Lets the application install its updates.
            return qsTr("Allow");
        case Updating.NotFound:
        case Updating.NotDownloaded:
        case Updating.NotInstalled:
            return qsTr("Try again");
        default:
            return "";
        }
    }
    readonly property bool waits: act !== "" && [Updating.Available, Updating.Ready, Updating.Barred].includes(Updates.stage)

    shown: Updates.open
    title: {
        switch (Updates.stage) {
        case Updating.Looking:
            return qsTr("Looking for an update…");
        case Updating.UpToDate:
            //: %1 is the name of the application.
            return qsTr("%1 is up to date").arg(application);
        case Updating.NotFound:
            return qsTr("Couldn't look for updates");
        case Updating.Barred:
            //: %1 is the name of the application.
            return qsTr("Let %1 install its updates?").arg(application);
        case Updating.Downloading:
        case Updating.Installing:
            return qsTr("Updating");
        case Updating.NotDownloaded:
            return qsTr("The update couldn't be downloaded");
        case Updating.NotInstalled:
            return qsTr("The update couldn't be installed");
        default:
            //: %1 is the number of the version.
            return qsTr("Version %1 is available").arg(Updates.newer);
        }
    }
    details: {
        switch (Updates.stage) {
        case Updating.Looking:
        case Updating.UpToDate:
            //: %1 is the number of the version that runs.
            return qsTr("Version %1").arg(Updates.version);
        case Updating.NotFound:
            return qsTr("Check your connection to the Internet, or try again later.");
        case Updating.Barred:
            //: %1 is the name of the application.
            return qsTr("Allow %1 in the settings that open, then come back here.").arg(application);
        case Updating.Downloading:
            //: %1 is the number of a version, and %2 a percentage.
            return qsTr("Version %1: %2 %").arg(Updates.newer).arg(Math.floor(Updates.progress * 100));
        case Updating.Installing:
            //: %1 is the name of the application.
            return qsTr("%1 closes to update. Then open it again.").arg(application);
        case Updating.NotDownloaded:
        case Updating.NotInstalled:
            //: %1 is the name of the application, and %2 the number of its version.
            return qsTr("%1 stays on version %2.").arg(application).arg(Updates.version);
        case Updating.Ready:
            //: %1 is the number of the version that runs.
            return qsTr("You have version %1. Your settings and your downloads are kept.").arg(Updates.version);
        default:
            if (Updates.page !== "")
                //: %1 is the address of a web page.
                return qsTr("Download it from %1.").arg(Updates.page);
            //: %1 is the number of the version that runs, and %2 the size of the download.
            return qsTr("You have version %1. Your settings and your downloads are kept. The update takes %2 MB.").arg(Updates.version).arg(Updates.size);
        }
    }
    answers: {
        const leave = Updates.stage === Updating.Barred ? qsTr("Not now") : waits ? qsTr("Later") : qsTr("Close");
        return act === "" ? [leave] : [leave, act];
    }
    focusIndex: Updates.focus - Updating.Leaving
    hints: {
        if (Touch.used)
            return [];
        const back = {
            button: HintBar.Back,
            label: answers[0]
        };
        const labels = [Updates.looks ? qsTr("Turn off") : qsTr("Turn on"), "", act];
        const accept = labels[Updates.focus];
        return accept === "" ? [back] : [back,
            {
                button: HintBar.Accept,
                label: accept
            }
        ];
    }
    onTapped: answer => Updates.choose(answer === 0 ? Updating.Leaving : Updating.Acting)

    more: Updates.whatsNew.length === 0 ? null : whatsNew

    Component {
        id: whatsNew

        Column {
            spacing: root.metrics.space2

            UiText {
                width: parent.width
                metrics: root.metrics
                textStyle: UiText.Label
                text: qsTr("What’s new")
            }

            Flickable {
                id: view

                readonly property bool shown: root.shown
                readonly property int steps: Updates.steps
                property int taken: steps

                function tell(): void {
                    Updates.place(!atYBeginning, !atYEnd);
                }

                width: parent.width
                // The rest of the dialog needs its room too.
                height: Math.min(contentHeight, 0.4 * root.maxContentHeight)
                contentHeight: sentences.height
                clip: contentHeight > height
                interactive: clip
                boundsBehavior: Flickable.DragOverBounds
                boundsMovement: Flickable.StopAtBounds
                contentItem.transform: Stretch {
                    view: view
                }
                onShownChanged: {
                    if (shown)
                        contentY = 0;
                }
                onAtYBeginningChanged: tell()
                onAtYEndChanged: tell()
                Component.onCompleted: tell()
                Component.onDestruction: Updates.place(false, false)
                onStepsChanged: {
                    const to = reading.running ? reading.to : contentY;
                    reading.to = Math.max(0, Math.min(contentHeight - height, to + (steps - taken) * height / 2));
                    taken = steps;
                    reading.restart();
                }

                Glide {
                    view: view
                }

                NumberAnimation {
                    id: reading

                    target: view
                    property: "contentY"
                    duration: Tokens.durationBase
                    easing.type: Tokens.easingMove
                }

                Column {
                    id: sentences

                    width: parent.width
                    spacing: root.metrics.space2

                    Repeater {
                        model: Updates.whatsNew

                        delegate: Item {
                            id: sentence

                            required property string modelData

                            width: sentences.width
                            height: words.height

                            UiText {
                                metrics: root.metrics
                                color: Tokens.textSecondary
                                text: "•"
                            }

                            UiText {
                                id: words

                                x: root.metrics.space4
                                width: parent.width - x
                                wrapMode: Text.Wrap
                                metrics: root.metrics
                                color: Tokens.textSecondary
                                text: sentence.modelData
                            }
                        }
                    }
                }

                // What goes on past an edge fades out there.
                Rectangle {
                    parent: view
                    width: view.width
                    height: root.metrics.space5
                    visible: !view.atYBeginning
                    gradient: Gradient {
                        GradientStop {
                            position: 0
                            color: Tokens.bgElevated
                        }

                        GradientStop {
                            position: 1
                            color: Qt.alpha(Tokens.bgElevated, 0)
                        }
                    }
                }

                Rectangle {
                    parent: view
                    y: view.height - height
                    width: view.width
                    height: root.metrics.space5
                    visible: !view.atYEnd
                    gradient: Gradient {
                        GradientStop {
                            position: 0
                            color: Qt.alpha(Tokens.bgElevated, 0)
                        }

                        GradientStop {
                            position: 1
                            color: Tokens.bgElevated
                        }
                    }
                }
            }
        }
    }

    SettingRow {
        x: -root.metrics.rowPadding
        width: parent.width - 2 * x
        metrics: root.metrics
        label: qsTr("Look for updates")
        focused: root.active && Updates.focus === Updating.Switch
        onTapped: Updates.choose(Updating.Switch)

        Toggle {
            anchors.right: parent?.right
            anchors.rightMargin: root.metrics.rowPadding
            anchors.verticalCenter: parent?.verticalCenter
            metrics: root.metrics
            on: Updates.looks
        }
    }
}
