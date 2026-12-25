pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The values of a setting on the right, and what they change on the left.
Item {
    id: root

    required property Browser browser
    required property WindowMetrics metrics
    // What the hints take at the bottom.
    required property real footHeight

    readonly property int setting: browser.settingAt(browser.setting).setting

    function explanation(): string {
        switch (setting) {
        case Browse.Voices:
            return qsTr("What the films and the series speak. One without this language plays in its original version, with subtitles.");
        case Browse.Subtitles:
            const console = browser.consoleLanguage();
            const hidden = console
            //: %1 is the language of the system, written as in the middle of a sentence.
            ? qsTr("They stay hidden while the voices are already in %1.").arg(console) : "";
            return [hidden, qsTr("The passages in another language are still translated, when the video allows it.")].filter(Boolean).join(" ");
        case Browse.NextEpisode:
            return qsTr("The next episode starts by itself, or is only offered during the credits.");
        case Browse.Companion:
            return qsTr("The home offers films that neither of you has watched. The other person signs in once, to share what they have watched.");
        case Browse.ConfirmButton:
            return qsTr("A Nintendo controller confirms with A, on the right. Bottom button confirms at the same place on every controller.");
        default:
            return "";
        }
    }

    SettingWords {
        id: words
    }

    Column {
        id: told

        x: root.metrics.marginX
        // Over the values in an upright window.
        y: root.metrics.upright ? 140 * root.metrics.unit : (parent.height - height) / 2
        width: Math.min(800 * root.metrics.unit, root.width - 2 * x)
        spacing: root.metrics.iconGap

        component Paragraph: UiText {
            width: parent.width
            wrapMode: Text.Wrap
            metrics: root.metrics
        }

        Paragraph {
            text: words.name(root.setting)
            textStyle: UiText.Display
        }

        Paragraph {
            visible: text !== ""
            text: root.explanation()
            color: Tokens.textSecondary
        }

        // As over a film.
        Paragraph {
            visible: root.setting === Browse.SubtitlesSize
            //: Shown as the subtitles of a film are, in the size that has the focus.
            text: qsTr("The subtitles will be this large.")
            // The size of the medium ones, for a screen of 720 lines.
            font.pixelSize: Math.round((root.browser.valueAt(root.browser.value).scale ?? 1) * 38 / 720 * root.metrics.unit * 1080)
            lineHeight: 1.2 * font.pixelSize
        }
    }

    FocusList {
        id: list

        readonly property real rowHeight: Math.max(84 * root.metrics.unit, root.metrics.leastTouch)
        readonly property real gap: 25 * root.metrics.unit
        // In an upright window.
        readonly property real under: told.y + told.height + root.metrics.space5
        readonly property int close: root.browser.closeValues()

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.lineX
        y: root.metrics.upright ? under : (parent.height - height) / 2
        width: root.metrics.upright ? root.width - 2 * root.metrics.lineX : 844 * root.metrics.unit
        height: root.metrics.upright ? Math.min(count * rowHeight + gap, root.height - under - root.footHeight) : Math.min(count, 9) * rowHeight
        clip: true
        entries: root.browser.valueCount()
        place: root.browser.value
        preferredHighlightBegin: rowHeight
        preferredHighlightEnd: height - rowHeight
        highlightMoveDuration: Tokens.durationBase
        // Once the page has its size.
        Component.onCompleted: Qt.callLater(positionViewAtIndex, currentIndex, ListView.Center)

        delegate: Item {
            id: line

            required property int index

            readonly property var value: root.browser.edition > 0 ? root.browser.valueAt(index) : ({})
            // The first of those that are only sorted by name.
            readonly property bool parted: index === list.close
            readonly property bool goesOn: y < list.contentY - 1 || y <= list.contentY + 1 && index > 0 || y + height >= list.contentY + list.height - 1 && index < list.count - 1

            width: list.width
            height: list.rowHeight + (parted ? list.gap : 0)
            opacity: !Touch.used && !ListView.isCurrentItem && goesOn ? 0.4 : 1

            Rectangle {
                visible: line.parted
                x: root.metrics.rowPadding
                y: (list.gap - height) / 2
                width: parent.width - 2 * x
                height: 2 * root.metrics.unit
                color: Tokens.strokeStrong
            }

            SettingRow {
                anchors.bottom: parent.bottom
                width: parent.width
                height: list.rowHeight - 2 * reach
                anchors.bottomMargin: reach
                reach: 6 * root.metrics.unit
                label: words.value(line.value)
                current: line.value.current ?? false
                focused: line.ListView.isCurrentItem && !Touch.used
                metrics: root.metrics
                onTapped: root.browser.touch(Browse.ValueLine, 0, line.index)
            }
        }
    }
}
