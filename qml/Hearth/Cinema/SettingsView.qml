pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// What the viewer likes: the settings, under their name.
Item {
    id: root

    required property Browser browser
    required property WindowMetrics metrics
    // What the menu and the hints take at the bottom.
    required property real footHeight

    readonly property var viewer: browser.edition > 0 ? browser.viewer() : ({})

    SettingWords {
        id: words
    }

    Row {
        id: heading

        x: list.x + root.metrics.marginX - root.metrics.lineX
        y: 180 * root.metrics.unit
        spacing: root.metrics.space5

        Avatar {
            id: avatar

            width: 120 * root.metrics.unit
            address: root.viewer.picture ?? ""
        }

        UiText {
            width: (quit.visible ? quit.x - parent.spacing : quit.x + quit.width) - parent.x - x
            height: avatar.height
            text: root.viewer.name || qsTr("Settings")
            elide: Text.ElideRight
            metrics: root.metrics
            textStyle: UiText.Display
        }
    }

    QuitButton {
        id: quit

        anchors.right: list.right
        anchors.rightMargin: root.metrics.marginX - root.metrics.lineX
        anchors.verticalCenter: heading.verticalCenter
        metrics: root.metrics
        onChosen: root.browser.left()
    }

    FocusList {
        id: list

        readonly property real rowHeight: Math.max(96 * root.metrics.unit, root.metrics.leastTouch)

        anchors.top: heading.bottom
        anchors.topMargin: 40 * root.metrics.unit
        anchors.bottom: parent.bottom
        anchors.bottomMargin: root.footHeight
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.metrics.upright ? root.width - 2 * root.metrics.lineX : Math.min(1100 * root.metrics.unit, root.width - 2 * root.metrics.marginX)
        clip: true
        // The account is the last one.
        entries: root.browser.edition > 0 ? root.browser.settingCount() + 1 : 0
        place: root.browser.setting
        preferredHighlightBegin: rowHeight
        preferredHighlightEnd: height - rowHeight
        highlightMoveDuration: Tokens.durationBase

        delegate: SettingRow {
            required property int index

            readonly property bool ofAccount: index === list.count - 1
            readonly property var setting: root.browser.edition > 0 && !ofAccount ? root.browser.settingAt(index) : ({})

            width: list.width
            height: list.rowHeight
            label: !ofAccount ? words.name(setting.setting) : root.browser.linked ? qsTr("Change account") : qsTr("Link a film server")
            value: ofAccount ? "" : words.value(setting)
            focused: root.browser.menu < 0 && ListView.isCurrentItem && !Touch.used
            metrics: root.metrics
            onTapped: root.browser.touch(Browse.SettingLine, 0, index)
        }
    }
}
