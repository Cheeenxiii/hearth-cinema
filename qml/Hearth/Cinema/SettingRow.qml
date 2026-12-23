import QtQuick
import Hearth.Design

// A line of the settings, or of the values of one.
Rectangle {
    id: root

    required property string label
    // At its end.
    property string value
    // It has a check mark.
    property bool current
    required property bool focused
    required property Metrics metrics

    radius: metrics.radiusMedium
    transform: Lift {
        target: root
        focused: root.focused
        pressScale: Tokens.rowPressScale
    }
    color: focused ? Tokens.bgElevated : "transparent"
    border.color: Tokens.focusRing
    border.width: focused ? metrics.focusFrameWidth : 0

    UiText {
        anchors.left: parent.left
        anchors.leftMargin: root.metrics.rowPadding
        anchors.right: end.left
        anchors.rightMargin: root.metrics.space3
        anchors.verticalCenter: parent.verticalCenter
        text: root.label
        elide: Text.ElideRight
        metrics: root.metrics
    }

    UiText {
        id: end

        anchors.right: parent.right
        anchors.rightMargin: root.metrics.rowPadding
        anchors.verticalCenter: parent.verticalCenter
        text: root.value
        color: root.focused ? Tokens.textPrimary : Tokens.textSecondary
        metrics: root.metrics
    }

    Icon {
        anchors.right: parent.right
        anchors.rightMargin: root.metrics.rowPadding
        anchors.verticalCenter: parent.verticalCenter
        visible: root.current
        name: "check"
        size: root.metrics.chevronSize
        color: Tokens.textPrimary
    }
}
