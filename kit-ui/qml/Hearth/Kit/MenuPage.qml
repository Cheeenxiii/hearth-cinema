pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Kit

// A page of the menu, or several that take each other's place. It is made when it
// opens: what leaves is a still picture, which follows nothing any more.
Passage {
    id: root

    required property Component content

    anchors.fill: parent

    Scene {
        id: scene

        ready: page.item?.ready ?? true
        patience: 200

        Loader {
            id: page

            anchors.fill: parent
            active: scene.current
            sourceComponent: root.content
        }
    }
}
