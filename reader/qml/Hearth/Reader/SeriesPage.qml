pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// A series: what it is, where to go on, and all its books.
ItemPage {
    id: root

    required property Reader reader

    readonly property var view: reader.series
    readonly property bool hasCopies: view.copies !== undefined && view.count > 0

    // Beside the main button.
    function copies(): var {
        switch (view.copies) {
        case "missing":
            return {
                icon: Icons.path("download-simple"),
                //: Copies the books of a series from its server.
                label: qsTr("Download")
            };
        case "pending":
            return {
                icon: Icons.path("x"),
                label: qsTr("Cancel")
            };
        default:
            return {
                icon: Icons.path("check"),
                label: qsTr("Downloaded")
            };
        }
    }

    item: ({
            name: view.title,
            facts: [view.authors, view.genres].map(names => (names ?? []).join(", ")).filter(Boolean).join(" · "),
            summary: view.summary,
            covers: view.cover ? [view.cover] : [],
            trouble: view.lacksRoom === true ? qsTr("Not enough space") : Words.trouble(view.trouble ?? "", view.server)
        })
    waiting: view.waiting === true
    icon: "books"
    coverShape: 1.42
    actions: {
        // There is one as soon as the series has a book.
        if (view.next === undefined)
            return [];
        const read = {
            icon: KitIcons.path("book-open"),
            label: Words.toRead(view.next)
        };
        return hasCopies ? [read, copies()] : [read];
    }
    action: view.action
    onActions: view.focus < 0
    entries: view.count
    place: view.place
    onArranged: columns => reader.setColumns(columns)
    onChosen: index => reader.choose(0, index)

    delegate: Item {
        id: cell

        required property int index

        width: GridView.view.cellWidth
        height: GridView.view.cellHeight

        CoverCard {
            width: cell.GridView.view.cardWidth
            metrics: root.metrics
            card: root.reader.edition, root.reader.bookAt(cell.index)
            focused: !root.covered && !Touch.used && cell.index === root.view.focus
            title: Words.book(card.name)
            onChosen: root.reader.choose(1, cell.index)
            onHeld: root.reader.chooseLong(cell.index)
        }
    }

    Hints {
        reader: root.reader
        metrics: root.metrics
        hints: {
            const hints = [
                {
                    button: HintBar.Back,
                    label: qsTr("Back")
                }
            ];
            if (!root.onActions)
                hints.push({
                    button: HintBar.Menu,
                    //: What can be done with a book.
                    label: qsTr("Options")
                });
            if (root.view.count > 0)
                hints.push({
                    button: HintBar.Accept,
                    label: root.onActions && root.action === 1 ? qsTr("Choose") : qsTr("Read")
                });
            return hints;
        }
    }
}
