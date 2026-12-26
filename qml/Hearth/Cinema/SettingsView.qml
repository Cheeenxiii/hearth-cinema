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

    readonly property var viewer: browser.edition > 0 ? browser.viewer() : ({})

    SettingWords {
        id: words
    }

    Column {
        id: page

        readonly property real rowHeight: Math.max(96 * root.metrics.unit, root.metrics.leastTouch)

        anchors.horizontalCenter: parent.horizontalCenter
        y: 180 * root.metrics.unit
        width: root.metrics.upright ? root.width - 2 * root.metrics.lineX : Math.min(1100 * root.metrics.unit, root.width - 2 * root.metrics.marginX)

        Row {
            spacing: root.metrics.space5
            leftPadding: root.metrics.marginX - root.metrics.lineX
            bottomPadding: 40 * root.metrics.unit

            Avatar {
                id: avatar

                width: 120 * root.metrics.unit
                address: root.viewer.picture ?? ""
            }

            UiText {
                width: parent.parent.width - 2 * parent.leftPadding - avatar.width - parent.spacing - (quit.visible ? quit.width + parent.spacing : 0)
                height: avatar.height
                text: root.viewer.name || qsTr("Settings")
                elide: Text.ElideRight
                metrics: root.metrics
                textStyle: UiText.Display
            }
        }

        Repeater {
            id: settings

            model: root.browser.edition > 0 ? root.browser.settingCount() : 0

            SettingRow {
                required property int index

                readonly property var setting: root.browser.edition > 0 ? root.browser.settingAt(index) : ({})

                width: parent.width
                height: page.rowHeight
                label: words.name(setting.setting)
                value: words.value(setting)
                focused: root.browser.menu < 0 && root.browser.setting === index && !Touch.used
                metrics: root.metrics
                onTapped: root.browser.touch(Browse.SettingLine, 0, index)
            }
        }

        SettingRow {
            width: parent.width
            height: page.rowHeight
            label: root.browser.linked ? qsTr("Change account") : qsTr("Link a film server")
            focused: root.browser.menu < 0 && root.browser.setting === settings.count && !Touch.used
            metrics: root.metrics
            onTapped: root.browser.touch(Browse.SettingLine, 0, settings.count)
        }
    }

    QuitButton {
        id: quit

        anchors.right: page.right
        anchors.rightMargin: root.metrics.marginX - root.metrics.lineX
        y: page.y + (avatar.height - height) / 2
        metrics: root.metrics
        onChosen: root.browser.left()
    }
}
