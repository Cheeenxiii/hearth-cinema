pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Cinema

// The keys on the left, with some genres below them, and what is found on the
// right.
Item {
    id: root

    required property Browser browser
    required property Metrics metrics

    // The menu does not have the focus.
    readonly property bool focused: browser.menu < 0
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
            readonly property real cellWidth: (width + gap) / 6
            readonly property real cellHeight: 78 * root.metrics.unit

            width: parent.width
            height: 7 * cellHeight - gap

            Repeater {
                model: root.browser.keys()

                Rectangle {
                    id: key

                    required property int index
                    required property string modelData

                    // Two wide ones, then the letters.
                    readonly property bool wide: index < 2
                    readonly property int span: wide ? 3 : 1
                    readonly property bool focused: root.focused && root.browser.searchPart === Browse.Keys && index === root.browser.key
                    readonly property color ink: focused ? Tokens.textOnFocus : Tokens.textPrimary

                    x: (wide ? index * span : (index - 2) % 6) * keys.cellWidth
                    y: wide ? 0 : (1 + Math.floor((index - 2) / 6)) * keys.cellHeight
                    width: span * keys.cellWidth - keys.gap
                    height: keys.cellHeight - keys.gap
                    radius: root.metrics.radiusMedium
                    color: focused ? Tokens.focusFill : Tokens.bgElevated
                    transform: Lift {
                        target: key
                        focused: key.focused
                    }

                    UiText {
                        anchors.centerIn: parent
                        //: The key that puts a space between two words.
                        text: key.modelData === " " ? qsTr("Space") : key.modelData
                        color: key.ink
                        metrics: root.metrics
                    }

                    Icon {
                        anchors.centerIn: parent
                        visible: key.modelData === ""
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
        text: qsTr("Nothing has this name or this genre.")
        color: Tokens.textSecondary
        metrics: root.metrics
    }

    GridView {
        id: results

        readonly property int columns: root.browser.foundColumns()
        readonly property real gap: root.metrics.homeTileGap
        // Of the ring around a title, which must not be cut.
        readonly property real ringRoom: 20 * root.metrics.unit
        readonly property real cardWidth: Math.min(264 * root.metrics.unit, (root.width - root.metrics.marginX - x - ringRoom + gap) / columns - gap)

        x: 664 * root.metrics.unit - ringRoom
        anchors.top: heading.bottom
        anchors.topMargin: 14 * root.metrics.unit
        anchors.bottom: parent.bottom
        width: ringRoom + columns * cellWidth
        leftMargin: ringRoom
        topMargin: ringRoom
        cellWidth: cardWidth + gap
        cellHeight: 1.42 * cardWidth + gap
        clip: true
        interactive: false
        model: root.browser.edition > 0 ? root.browser.foundCount() : 0
        currentIndex: root.browser.found
        // A new model sends the grid back to its start.
        onModelChanged: currentIndex = Qt.binding(() => root.browser.found)
        // The line that has the focus is at the top.
        highlightRangeMode: GridView.ApplyRange
        preferredHighlightBegin: ringRoom
        preferredHighlightEnd: ringRoom + cellHeight
        highlightMoveDuration: Tokens.durationSlow
        // The last line comes to the top too.
        footer: Item {
            width: 1
            height: results.height - results.ringRoom - results.cellHeight
        }

        delegate: Item {
            id: cell

            required property int index

            width: results.cellWidth
            height: results.cellHeight

            PosterCard {
                width: results.cardWidth
                height: parent.height - results.gap
                title: root.browser.edition > 0 ? root.browser.foundAt(cell.index) : ({})
                focused: root.focused && root.browser.searchPart === Browse.Found && cell.index === root.browser.found
                metrics: root.metrics
            }
        }
    }
    // The hints are read over it.
    Rectangle {
        anchors.left: results.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 140 * root.metrics.unit
        gradient: Gradient {
            GradientStop {
                position: 0
                color: Qt.alpha(Tokens.bgBase, 0)
            }
            GradientStop {
                position: 0.5
                color: Tokens.bgBase
            }
        }
    }
}
