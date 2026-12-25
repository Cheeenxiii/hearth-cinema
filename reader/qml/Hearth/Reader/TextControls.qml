pragma ComponentBehavior: Bound

import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// Where the reader is in a novel, over its pages.
Appearing {
    id: root

    required property Reader reader
    required property WindowMetrics metrics

    readonly property var view: reader.reading

    function label(control: string): string {
        switch (control) {
        case "previous":
            //: The book before this one.
            return qsTr("Previous");
        case "next":
            //: The book after this one.
            return qsTr("Next");
        case "contents":
            //: The chapters of a book.
            return qsTr("Contents");
        default:
            //: How the text of a book is shown.
            return qsTr("Text");
        }
    }

    function icon(control: string): string {
        switch (control) {
        case "previous":
            return "skip-back";
        case "next":
            return "skip-forward-bold";
        case "contents":
            return "list-bullets";
        default:
            return "text-aa";
        }
    }

    function place(): string {
        if (bar.sought >= 0)
            return Words.pages(root.reader.pageAt(bar.sought), 0, view.pages);
        if (view.counted !== true)
            return "";
        return Words.pages(view.first, view.last, view.pages);
    }

    function pagesLeft(): string {
        if (view.left === undefined || bar.sought >= 0)
            return "";
        if (view.left === 0)
            return qsTr("Last page of this chapter");
        return qsTr("%n more page(s) in this chapter", "", view.left);
    }

    OverPages {
        anchors.top: parent.top
        anchors.topMargin: -SafeArea.top
        x: -SafeArea.left
        width: parent.width + SafeArea.left + SafeArea.right
        height: SafeArea.top + header.y + header.height + root.metrics.space4
    }

    Header {
        id: header

        y: root.metrics.space4
        reader: root.reader
        metrics: root.metrics
        overPages: true
        titleWidth: root.width - 300 * root.metrics.unit
        title: {
            const book = root.view.book;
            if (!book || book.name.title !== "")
                return book?.name.title ?? "";
            //: %1 is a series, and %2 one of its books.
            return qsTr("%1 · %2").arg(book.series).arg(Words.book(book.name));
        }
    }

    OverPages {
        anchors.bottom: parent.bottom
        anchors.bottomMargin: -SafeArea.bottom
        x: -SafeArea.left
        width: parent.width + SafeArea.left + SafeArea.right
        height: column.height + 2 * root.metrics.space5 + SafeArea.bottom

        Column {
            id: column

            x: root.metrics.marginX + SafeArea.left
            y: root.metrics.space5
            width: root.width - 2 * root.metrics.marginX
            spacing: root.metrics.space3

            UiText {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(implicitWidth, parent.width)
                elide: Text.ElideRight
                metrics: root.metrics
                visible: text !== ""
                text: bar.sought < 0 ? root.view.chapter ?? "" : ""
            }

            UiText {
                anchors.horizontalCenter: parent.horizontalCenter
                metrics: root.metrics
                textStyle: UiText.Label
                color: Tokens.textTertiary
                text: root.visible ? [root.place(), root.pagesLeft()].filter(it => it !== "").join(" · ") : ""
            }

            SeekBar {
                id: bar

                width: parent.width
                metrics: root.metrics
                enabled: root.view.counted === true
                opacity: enabled ? 1 : 0
                value: root.view.place ?? 0
                last: Math.max(1, (root.view.places ?? 1) - 1)
                focused: !Touch.used && root.view.over === "controls" && root.view.control < 0
                onChosen: place => root.reader.seekTo(place)
            }

            Pills {
                metrics: root.metrics

                Repeater {
                    model: (root.view.buttons ?? []).length

                    delegate: IconPill {
                        required property int index

                        readonly property string control: root.view.buttons?.[index] ?? ""

                        metrics: root.metrics
                        icon: root.icon(control)
                        text: root.label(control)
                        focused: !Touch.used && root.view.over === "controls" && root.view.control === index
                        overPages: true
                        onChosen: root.reader.choose(0, index)
                    }
                }
            }
        }
    }
}
