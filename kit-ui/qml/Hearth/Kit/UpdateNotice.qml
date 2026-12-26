import QtQuick
import Hearth.Design
import Hearth.Kit

// Tells once of a newer version of the application, over its home.
Rectangle {
    id: root

    required property WindowMetrics metrics
    // The home shows, and nothing is over it.
    required property bool atHome
    readonly property bool wanted: atHome && Updates.news

    width: metrics.upright ? parent.width - 2 * metrics.marginX : words.implicitWidth + words.x + metrics.space5
    height: words.height + 2 * metrics.space4
    radius: metrics.radiusMedium
    color: Tokens.bgElevated
    enabled: wanted
    visible: opacity > 0
    opacity: wanted ? 1 : 0

    CrossFade on opacity {}

    // The application looks again after a day at most.
    Timer {
        interval: 60 * 1000
        repeat: true
        triggeredOnStart: true
        running: root.atHome
        onTriggered: Updates.atHome()
    }

    Timer {
        interval: 10 * 1000
        // Nobody reads it while the application goes on hidden.
        running: root.wanted && Qt.application.state === Qt.ApplicationActive
        onTriggered: Updates.tell()
    }

    // What is under it is not touched.
    Tap {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: Updates.show()
    }

    Icon {
        id: mark

        x: root.metrics.space4
        anchors.verticalCenter: parent.verticalCenter
        name: "download-simple"
        size: root.metrics.iconRow
        color: Tokens.textPrimary
    }

    Column {
        id: words

        x: mark.x + mark.width + root.metrics.iconGap
        anchors.verticalCenter: parent.verticalCenter

        UiText {
            metrics: root.metrics
            textStyle: UiText.Label
            //: %1 is the number of the version.
            text: qsTr("Version %1 is available").arg(Updates.newer)
        }

        UiText {
            metrics: root.metrics
            textStyle: UiText.Caption
            color: Tokens.textSecondary
            text: Updates.page === "" ? qsTr("Update from the settings.") : qsTr("See the settings.")
        }
    }
}
