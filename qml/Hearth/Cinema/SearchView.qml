pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Cinema

// The keys on the left, with some genres or people below them, and what is found
// on the right. In an upright window, the keys are at the bottom, under the
// thumb. A finger uses the keyboard of the system where it has one, and what it
// types is over the ideas.
Item {
    id: root

    required property Browser browser
    required property WindowMetrics metrics
    // What the menu takes at the bottom.
    required property real footHeight

    // The most of it: under the first touch, the keys do not follow the hints
    // that go away.
    property real foot: 0
    onFootHeightChanged: foot = Math.max(foot, footHeight)
    Component.onCompleted: {
        foot = footHeight;
        // What was found stays in sight on the way back from a title.
        if (text === "")
            field.item?.open();
    }

    // The menu does not have the focus.
    readonly property bool focused: browser.menu < 0 && !Touch.used
    readonly property string text: browser.edition > 0 ? browser.searchText() : ""

    Column {
        id: typing

        x: root.metrics.marginX
        y: root.metrics.upright && !Touch.typesOnSystem ? root.height - root.foot - height - spacing : 140 * root.metrics.unit
        width: root.metrics.upright ? root.width - 2 * x : 504 * root.metrics.unit
        spacing: 16 * root.metrics.unit

        // What it takes over what is found.
        readonly property real below: root.metrics.upright && Touch.typesOnSystem ? height + spacing : 0

        Loader {
            id: field

            width: parent.width
            active: Touch.typesOnSystem
            visible: active
            sourceComponent: SystemField {
                metrics: root.metrics
                text: root.text
                title: placeholder
                placeholder: qsTr("Film, series or actor")
                inputMethodHints: Qt.ImhNoAutoUppercase
                enterKey: Qt.EnterKeySearch
                // Under the page of a title.
                held: root.browser.depth > 0
                onEdited: text => root.browser.searchFor(text)
                onAccepted: Qt.inputMethod.hide()
            }
        }

        Item {
            id: keys

            visible: !Touch.typesOnSystem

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

        // Side by side in an upright window, where the room is for what is found.
        FocusList {
            id: ideas

            readonly property list<string> names: root.browser.edition > 0 ? root.browser.ideas() : []
            readonly property real lineHeight: 62 * root.metrics.unit
            // Where the word of an idea starts in it.
            readonly property real wordX: 24 * root.metrics.unit

            // From one side of an upright window to the other, its words on the margins.
            x: root.metrics.upright ? -typing.x : 0
            width: root.metrics.upright ? root.width : parent.width
            leftMargin: root.metrics.upright ? root.metrics.marginX - wordX : 0
            rightMargin: leftMargin
            height: root.metrics.upright ? lineHeight : count * lineHeight
            orientation: root.metrics.upright ? ListView.Horizontal : ListView.Vertical
            entries: names.length
            place: root.browser.idea
            preferredHighlightBegin: leftMargin
            preferredHighlightEnd: root.metrics.upright ? width - rightMargin : height

            delegate: Rectangle {
                id: idea

                required property int index

                readonly property bool focused: root.focused && root.browser.searchPart === Browse.Ideas && index === root.browser.idea

                width: Math.min(Math.ceil(name.implicitWidth), typing.width - 2 * name.x) + 2 * name.x
                height: ideas.lineHeight
                radius: height / 2
                color: focused ? Tokens.focusFill : "transparent"

                Tap {
                    onTapped: root.browser.touch(Browse.SearchIdea, 0, idea.index)
                }

                UiText {
                    id: name

                    x: ideas.wordX
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 2 * x
                    text: ideas.names[idea.index] ?? ""
                    color: idea.focused ? Tokens.textOnFocus : Tokens.textSecondary
                    elide: Text.ElideRight
                    metrics: root.metrics
                }
            }
        }
    }

    Row {
        id: heading

        anchors.left: results.left
        anchors.leftMargin: results.leftMargin
        y: typing.below + (root.metrics.upright ? 154 : 140) * root.metrics.unit
        height: 46 * root.metrics.unit
        spacing: 4 * root.metrics.unit
        visible: !Touch.typesOnSystem || root.text === ""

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

        x: (root.metrics.upright ? root.metrics.marginX : 664 * root.metrics.unit) - ringRoom
        anchors.top: heading.visible ? heading.bottom : heading.top
        anchors.topMargin: 14 * root.metrics.unit
        anchors.bottom: root.metrics.upright && !Touch.typesOnSystem ? typing.top : parent.bottom
        anchors.bottomMargin: Touch.typesOnSystem ? root.footHeight : 0
        room: root.width - root.metrics.marginX - x + ringRoom
        browser: root.browser
        metrics: root.metrics
        focused: root.focused && root.browser.searchPart === Browse.Found
    }
}
