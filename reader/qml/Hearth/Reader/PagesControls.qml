pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Reader

// Where the reader is in the book, and how it is shown, over the pages.
Appearing {
    id: root

    required property Reader reader
    required property Metrics metrics

    readonly property var view: reader.reading

    function label(control: string): string {
        switch (control) {
        case "previous":
            //: The book before this one.
            return qsTr("Previous");
        case "next":
            //: The book after this one.
            return qsTr("Next");
        case "display":
            if (view.display === "two")
                return qsTr("Two pages");
            //: The pages one under the other, as webtoons are read.
            return view.display === "one" ? qsTr("One page") : qsTr("Strip");
        case "direction":
            return view.rightToLeft ? qsTr("Right to left") : qsTr("Left to right");
        case "shift":
            //: Changes which pages are side by side, by one page.
            return qsTr("Shift by one page");
        default:
            return "";
        }
    }

    function icon(control: string): string {
        switch (control) {
        case "previous":
            return "skip-back";
        case "next":
            return "skip-forward-bold";
        case "display":
            return view.display === "two" ? "book-open" : view.display === "one" ? "file" : "scroll";
        case "direction":
            return view.rightToLeft ? "arrow-left" : "arrow-right";
        default:
            return "swap";
        }
    }

    function pages(): string {
        if (bar.sought < 0)
            return Words.pages(view.first + 1, view.last + 1, view.pages);
        return Words.pages((reader.spreadAt(bar.sought).pages[0]?.page ?? 0) + 1, 0, view.pages);
    }

    OverPages {
        width: parent.width
        height: header.y + header.height + root.metrics.space4
    }

    Header {
        id: header

        y: root.metrics.space4
        reader: root.reader
        metrics: root.metrics
        overPages: true
        titleWidth: root.width - 300 * root.metrics.unit
        //: %1 is a series, and %2 one of its books.
        title: root.view.book ? qsTr("%1 · %2").arg(root.view.book.series).arg(Words.book(root.view.book.name)) : ""
    }

    OverPages {
        anchors.bottom: parent.bottom
        width: parent.width
        height: column.height + 2 * root.metrics.space5

        Column {
            id: column

            x: root.metrics.marginX
            y: root.metrics.space5
            width: parent.width - 2 * x
            spacing: root.metrics.space4

            UiText {
                anchors.horizontalCenter: parent.horizontalCenter
                metrics: root.metrics
                textStyle: UiText.Label
                text: root.visible && root.view.pages ? root.pages() : ""
            }

            SeekBar {
                id: bar

                width: parent.width
                metrics: root.metrics
                goesLeft: root.view.goesLeft === true
                value: root.view.spread ?? 0
                last: Math.max(1, (root.view.spreads ?? 1) - 1)
                focused: !root.reader.touch && root.view.control < 0
                onChosen: place => root.reader.seekTo(place)
            }

            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: root.metrics.space3

                Repeater {
                    model: (root.view.buttons ?? []).length

                    delegate: IconPill {
                        required property int index

                        readonly property string control: root.view.buttons?.[index] ?? ""

                        metrics: root.metrics
                        icon: root.icon(control)
                        text: root.label(control)
                        focused: !root.reader.touch && root.view.control === index
                        overPages: true
                        onChosen: root.reader.choose(0, index)
                    }
                }
            }
        }
    }
}
