pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// What is shown over the film: its title and the buttons above the seek bar,
// or the thumbnails while the viewer looks for another place.
Item {
    id: root

    required property Player player
    // Knows the episodes and the channels.
    required property Browser browser
    required property WindowMetrics metrics

    readonly property bool searching: player.target >= 0
    // The search of the buttons, which covers the film with its pictures; that
    // of a finger leaves it to be seen.
    readonly property bool browsing: searching && !player.held
    readonly property bool choosing: player.list !== Cinema.NoControl
    readonly property bool zapping: player.chosen >= 0
    // What the channel shows, where the viewer is in it.
    readonly property var programme: player.live && browser?.edition > 0 ? browser.programmeShown(player.current, browser.guideNow - 1000 * secondsBehind) : ({})
    // How far behind a channel is; 0 when it is live.
    readonly property real behind: player.live && player.length > 0 ? player.behind(player.position) : 0
    readonly property int secondsBehind: Math.round(behind)
    readonly property bool open: player.focus !== Cinema.NoControl
    // The controls have closed over a film that is still paused. It reads the
    // focus itself: `open` may follow later, once the film is paused.
    readonly property bool resting: player.paused && player.focus === Cinema.NoControl && !searching && !choosing && !zapping

    // Its outer thirds are its sides.
    Tap {
        onTapped: eventPoint => root.player.touchFilm(Math.trunc(eventPoint.position.x * 3 / root.width) - 1)
    }

    Bleed {
        // The film stays bright enough to be seen, and the text readable on any
        // picture.
        Rectangle {
            anchors.fill: parent
            opacity: root.open || root.searching ? 1 : root.resting ? 0.7 : 0
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: Qt.rgba(0, 0, 0, 0.5)
                }
                GradientStop {
                    position: 0.28
                    // The time and scene stand higher than the rest.
                    color: Qt.rgba(0, 0, 0, root.browsing ? 0.5 : 0.18)
                }
                GradientStop {
                    position: 0.5
                    // The subtitles are above the title.
                    color: Qt.rgba(0, 0, 0, root.browsing ? 0.66 : 0.25)
                }
                GradientStop {
                    position: 0.62
                    color: Qt.rgba(0, 0, 0, 0.72)
                }
                GradientStop {
                    position: 1
                    color: Qt.rgba(0, 0, 0, 0.94)
                }
            }

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }
        }

        // The lines of a list are read on a darker picture.
        Rectangle {
            anchors.fill: parent
            opacity: root.choosing || root.zapping ? 1 : 0
            gradient: Gradient {
                GradientStop {
                    position: 0.05
                    color: "transparent"
                }
                GradientStop {
                    position: 0.35
                    color: Qt.rgba(0, 0, 0, 0.55)
                }
                GradientStop {
                    position: 0.55
                    color: Qt.rgba(0, 0, 0, 0.8)
                }
                GradientStop {
                    position: 1
                    color: Qt.rgba(0, 0, 0, 0.94)
                }
            }

            Behavior on opacity {
                NumberAnimation {
                    duration: Tokens.durationBase
                }
            }
        }
    }

    Column {
        x: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: (root.resting ? 110 : 366) * root.metrics.unit
        opacity: root.open || root.resting ? 1 : 0

        Behavior on anchors.bottomMargin {
            enabled: root.player.paused

            NumberAnimation {
                duration: Tokens.durationBase
                easing.type: Tokens.easingMove
            }
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }

        UiText {
            width: root.width - 2 * root.metrics.marginX
            text: root.player.title
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Title
        }

        UiText {
            width: root.width - 2 * root.metrics.marginX
            visible: text !== ""
            text: root.programme.name ?? ""
            elide: Text.ElideRight
            color: Tokens.textSecondary
            metrics: root.metrics
            textStyle: UiText.Body
        }

        UiText {
            visible: root.player.paused
            text: qsTr("Paused")
            color: Tokens.textSecondary
            metrics: root.metrics
            textStyle: UiText.Label
        }

        UiText {
            visible: root.player.missingVoices !== ""
            //: The film does not speak the language that the viewer likes, %1, written as in the middle of a sentence.
            text: qsTr("Not available in %1").arg(root.player.missingVoices)
            color: Tokens.textSecondary
            metrics: root.metrics
            textStyle: UiText.Label
        }
    }

    Row {
        id: buttons

        readonly property string focusedLabel: children.find(button => button.focused)?.label ?? ""

        x: root.metrics.marginX - (root.metrics.buttonHeight - root.metrics.iconRow) / 2
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 224 * root.metrics.unit
        spacing: 20 * root.metrics.unit
        opacity: root.open || root.choosing ? 1 : 0
        enabled: opacity === 1 && !root.player.awaitsTap

        component Action: ActionButton {
            required property int control

            metrics: root.metrics
            focused: root.player.focus === control
            open: root.player.list === control
            opacity: root.choosing && !open ? 0.45 : 1
            onTapped: root.player.touchControl(control)
        }

        ActionPill {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.player.inIntro
            label: qsTr("Skip intro")
            focused: root.player.focus === Cinema.SkipIntro
            current: true
            overFilm: true
            opacity: root.choosing ? 0.45 : 1
            metrics: root.metrics
            onTapped: root.player.touchControl(Cinema.SkipIntro)
        }

        Action {
            control: Cinema.Restart
            visible: root.player.seekable && !root.player.live
            icon: KitIcons.path("arrow-counter-clockwise")
            //: Plays the film again from its beginning.
            label: qsTr("Restart")
        }

        Action {
            control: Cinema.GoLive
            visible: root.behind > 0
            icon: KitIcons.path("broadcast")
            //: Goes on with what the channel shows now.
            label: qsTr("Back to live")
        }

        Action {
            control: Cinema.Next
            visible: root.player.hasNext
            icon: KitIcons.path("skip-forward")
            label: qsTr("Next episode")
        }

        Action {
            control: Cinema.Episodes
            visible: root.player.hasEpisodes
            icon: KitIcons.path("cards-three")
            label: qsTr("Episodes")
        }

        Action {
            control: Cinema.Channels
            visible: root.player.live && root.browser.channelCount() > 1
            icon: KitIcons.path("television")
            label: qsTr("Channels")
        }

        Action {
            id: subtitles

            control: Cinema.Subtitles
            visible: root.player.hasSubtitles
            icon: KitIcons.path("subtitles")
            label: qsTr("Subtitles")
        }

        Action {
            id: voices

            control: Cinema.Voices
            visible: root.player.hasVoices
            icon: KitIcons.path("waveform")
            //: Opens the list of the voices of the film, in their languages.
            label: qsTr("Audio")
        }

        Action {
            control: Cinema.Shrink
            visible: root.player.canShrink
            icon: KitIcons.path("picture-in-picture")
            //: Goes on with the film in a small window over the other applications.
            label: qsTr("Small window")
        }

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    Passage {
        anchors.fill: parent
        showing: root.choosing ? String(root.player.list) : ""

        Scene {
            TrackList {
                x: Math.min(buttons.x + (root.player.list === Cinema.Voices ? voices.x : subtitles.x), root.width - root.metrics.marginX - width)
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 320 * root.metrics.unit
                room: parent.height - anchors.bottomMargin
                player: root.player
                metrics: root.metrics
            }
        }
    }

    Passage {
        anchors.fill: parent
        showing: root.zapping ? "dial" : ""

        Scene {
            DialRow {
                width: parent.width
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 120 * root.metrics.unit
                player: root.player
                browser: root.browser
                metrics: root.metrics
            }
        }
    }

    ThumbnailStrip {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 224 * root.metrics.unit
        player: root.player
        metrics: root.metrics
        shown: root.browsing
    }

    SeekBar {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: root.metrics.marginX
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 104 * root.metrics.unit
        player: root.player
        metrics: root.metrics
        focused: root.searching || root.player.focus === Cinema.Bar
        opacity: root.open || root.searching ? 1 : 0

        Behavior on opacity {
            NumberAnimation {
                duration: Tokens.durationBase
            }
        }
    }

    SkipSign {
        anchors.fill: parent
        player: root.player
        metrics: root.metrics
    }

    BackButton {
        // A film that is slow to open does not hold the viewer either.
        wanted: root.open || root.choosing || root.zapping || root.player.failed || !root.player.visible
        overPicture: true
        enabled: !root.player.awaitsTap
        metrics: root.metrics
        onChosen: root.player.touchBack()
    }

    OfferView {
        anchors.fill: parent
        player: root.player
        metrics: root.metrics
    }

    Hints {
        buttonLabels: root.player.buttonLabels
        confirmsRight: root.player.confirmsRight
        wanted: root.open || root.searching || root.choosing || root.zapping || root.player.failed
        metrics: root.metrics
        accept: {
            if (root.player.failed)
                return "";
            if (root.searching)
                //: Plays the film from the place that was looked for.
                return qsTr("Play from here");
            if (root.zapping)
                return qsTr("Watch");
            if (root.choosing)
                return qsTr("Choose");
            if (root.player.focus !== Cinema.Bar)
                return buttons.focusedLabel;
            return root.player.paused ? qsTr("Play") : qsTr("Pause");
        }
        back: {
            if (root.searching)
                return qsTr("Cancel");
            if (root.player.failed)
                return qsTr("Close");
            if (root.player.secondList)
                return qsTr("Back");
            if (root.choosing || root.zapping)
                //: Closes the list of the voices, of the subtitles, of the episodes or of the channels.
                return qsTr("Close");
            //: Hides the buttons shown over the film.
            return qsTr("Hide");
        }
    }

    UiText {
        anchors.centerIn: parent
        width: Math.min(root.metrics.readingWidth, root.width - 2 * root.metrics.marginX)
        visible: root.player.failed
        //: The channel is one of the television.
        text: root.player.live ? qsTr("This channel can't be watched right now.") : qsTr("This film can't be played.")
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        metrics: root.metrics
        textStyle: UiText.Heading
    }
}
