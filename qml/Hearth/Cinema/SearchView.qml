pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The keys on the left, with some genres or people below them, and what is found
// on the right.
Item {
    id: root

    required property Browser browser
    required property Metrics metrics

    // The menu does not have the focus.
    readonly property bool focused: browser.menu < 0 && !Touch.used
    readonly property string text: browser.edition > 0 ? browser.searchText() : ""

    Column {
        id: typing

        x: root.metrics.marginX
        y: 140 * root.metrics.unit
        width: 504 * root.metrics.unit
        spacing: 16 * root.metrics.unit

        Item {
            id: keys

            readonly property real gap: 4 * root.metrics.unit
            readonly property real cellWidth: (width + gap) / root.browser.keyColumns()
            readonly property real cellHeight: 78 * root.metrics.unit

            width: parent.width
            height: childrenRect.height

            Repeater {
                model: root.browser.keyCount()

                Rectangle {
                    id: key

                    required property int index

                    readonly property var place: root.browser.keyAt(index)
                    readonly property bool focused: root.focused && root.browser.searchPart === Browse.Keys && index === root.browser.key
                    readonly property color ink: focused ? Tokens.textOnFocus : Tokens.textPrimary

                    x: place.column * keys.cellWidth
                    y: place.line * keys.cellHeight
                    width: place.span * keys.cellWidth - keys.gap
                    height: keys.cellHeight - keys.gap
                    radius: root.metrics.radiusMedium
                    color: focused ? Tokens.focusFill : Tokens.bgElevated
                    transform: Lift {
                        target: key
                        focused: key.focused
                    }

                    Tap {
                        onTapped: root.browser.touch(Browse.SearchKey, 0, key.index)
                    }

                    UiText {
                        anchors.centerIn: parent
                        //: The key that puts a space between two words.
                        text: key.place.letter ?? (key.place.erases ? "" : qsTr("Space"))
                        color: key.ink
                        metrics: root.metrics
                    }

                    Icon {
                        anchors.centerIn: parent
                        visible: key.place.erases ?? false
                        name: "backspace"
                        size: root.metrics.iconRow
                        color: key.ink
                    }
                }
            }
        }

        Column {
            Repeater {
                model: root.browser.edition > 0 ? root.browser.ideas() : []

                Rectangle {
                    id: idea

                    required property int index
                    required property string modelData

                    readonly property bool focused: root.focused && root.browser.searchPart === Browse.Ideas && index === root.browser.idea

                    width: Math.min(name.implicitWidth, typing.width - 2 * name.x) + 2 * name.x
                    height: 62 * root.metrics.unit
                    radius: height / 2
                    color: focused ? Tokens.focusFill : "transparent"

                    Tap {
                        onTapped: root.browser.touch(Browse.SearchIdea, 0, idea.index)
                    }

                    UiText {
                        id: name

                        x: 24 * root.metrics.unit
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 2 * x
                        text: idea.modelData
                        color: idea.focused ? Tokens.textOnFocus : Tokens.textSecondary
                        elide: Text.ElideRight
                        metrics: root.metrics
                    }
                }
            }
        }
    }

    Row {
        id: heading

        anchors.left: results.left
        anchors.leftMargin: results.leftMargin
        y: typing.y
        height: 46 * root.metrics.unit
        spacing: 4 * root.metrics.unit

        UiText {
            anchors.verticalCenter: parent.verticalCenter
            text: root.text || qsTr("Recently added")
            metrics: root.metrics
            textStyle: UiText.Heading
        }

        // Where the next letter goes.
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.text !== ""
            width: 4 * root.metrics.unit
            height: parent.height
            color: Tokens.textPrimary
        }
    }

    UiText {
        anchors.left: heading.left
        anchors.top: results.top
        visible: root.text !== "" && results.count === 0
        text: qsTr("Nothing matches.")
        color: Tokens.textSecondary
        metrics: root.metrics
    }

    PosterGrid {
        id: results

        x: 664 * root.metrics.unit - ringRoom
        anchors.top: heading.bottom
        anchors.topMargin: 14 * root.metrics.unit
        anchors.bottom: parent.bottom
        room: root.width - root.metrics.marginX - x + ringRoom
        browser: root.browser
        metrics: root.metrics
        focused: root.focused && root.browser.searchPart === Browse.Found
    }
}
