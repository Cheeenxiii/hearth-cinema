import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// A series: what it is, where to go on, and all its books.
Item {
    id: root

    required property Reader reader
    required property WindowMetrics metrics
    required property bool covered

    readonly property var view: reader.series
    readonly property bool focused: !covered && !Touch.used
    // The button has the focus, and not a book.
    readonly property bool atTop: view.focus < 0

    // What the books take of the top of the screen, under the bar of the system.
    readonly property real above: metrics.upright ? SafeArea.top : 0

    function stayAtTop() {
        if (atTop && !books.moving && !rise.running)
            books.contentY = books.originY;
    }

    onAtTopChanged: {
        if (atTop)
            rise.restart();
    }

    // It opens at its top, and does not go there.
    Component.onCompleted: rise.stop()

    readonly property bool hasCopies: view.copies !== undefined && view.count > 0

    function isFocused(button: int): bool {
        return focused && atTop && view.button === button;
    }

    // Goes on with the series.
    component ReadButton: PillButton {
        visible: root.view.next !== undefined
        metrics: root.metrics
        focused: root.isFocused(0) || Touch.used && root.metrics.upright
        text: Words.toRead(root.view.next)

        Tap {
            onTapped: root.reader.choose(0, 0)
        }
    }

    CoverGrid {
        id: books

        anchors.fill: parent
        anchors.topMargin: -root.above
        anchors.bottomMargin: -SafeArea.bottom
        reader: root.reader
        metrics: root.metrics
        model: root.view.count
        place: Math.max(0, root.view.focus)
        highlightRangeMode: root.atTop ? GridView.NoHighlightRange : GridView.ApplyRange
        topMargin: 0
        // Out of the shade.
        preferredHighlightBegin: root.metrics.upright ? 150 * root.metrics.unit + root.above : root.metrics.space4
        // The grid moves when its books come, or when what tells about the
        // series grows.
        onCountChanged: Qt.callLater(root.stayAtTop)
        onOriginYChanged: Qt.callLater(root.stayAtTop)

        NumberAnimation on contentY {
            id: rise

            running: false
            to: books.originY
            duration: Tokens.durationSlow
            easing.type: Tokens.easingMove
        }

        header: Item {
            // The grid starts after the margin.
            width: root.width - 2 * root.metrics.marginX
            height: about.y + Math.max(cover.height, about.height) + root.metrics.space6 + (under.visible ? under.height + root.metrics.space5 : 0)

            Cover {
                id: cover

                y: about.y
                width: (root.metrics.upright ? 340 : 300) * root.metrics.unit
                height: 1.42 * width
                metrics: root.metrics
                address: root.view.cover ?? ""
            }

            Column {
                id: about

                anchors.left: cover.right
                anchors.leftMargin: root.metrics.upright ? root.metrics.space5 : root.metrics.space6
                anchors.right: parent.right
                y: (root.metrics.upright ? 156 : 132) * root.metrics.unit + root.above
                spacing: root.metrics.space3

                UiText {
                    width: parent.width
                    metrics: root.metrics
                    textStyle: root.metrics.upright ? UiText.Title : UiText.Display
                    text: root.view.title ?? ""
                    elide: Text.ElideRight
                    maximumLineCount: root.metrics.upright ? 3 : 2
                    wrapMode: Text.Wrap
                }

                UiText {
                    width: parent.width
                    visible: text !== ""
                    metrics: root.metrics
                    textStyle: UiText.Label
                    color: Tokens.textSecondary
                    text: [root.view.authors, root.view.genres].map(names => (names ?? []).join(", ")).filter(Boolean).join(" · ")
                    elide: Text.ElideRight
                }

                UiText {
                    width: Math.min(parent.width, 1200 * root.metrics.unit)
                    visible: text !== ""
                    metrics: root.metrics
                    textStyle: UiText.Label
                    color: Tokens.textSecondary
                    text: root.view.summary ?? ""
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                    maximumLineCount: 4
                }

                Item {
                    width: 1
                    height: root.metrics.space2
                    visible: beside.visible
                }

                Flow {
                    id: beside

                    width: parent.width
                    visible: !root.metrics.upright
                    spacing: root.metrics.space3

                    ReadButton {}

                    PillButton {
                        visible: root.hasCopies
                        metrics: root.metrics
                        focused: root.isFocused(1)
                        text: {
                            switch (root.view.copies) {
                            case "missing":
                                //: Copies the books of a series from its server.
                                return qsTr("Download the series");
                            case "pending":
                                return qsTr("Cancel the downloads");
                            default:
                                return qsTr("Remove the downloads");
                            }
                        }

                        Tap {
                            onTapped: root.reader.choose(0, 1)
                        }
                    }
                }

                UiText {
                    visible: root.view.lacksRoom === true
                    metrics: root.metrics
                    textStyle: UiText.Label
                    text: qsTr("Not enough space")
                }

                UiText {
                    visible: root.view.trouble !== undefined
                    metrics: root.metrics
                    text: Words.trouble(root.view.trouble ?? "")
                }

                Waiting {
                    metrics: root.metrics
                    expected: root.view.waiting === true
                }
            }

            // Of an upright window, from one margin to the other.
            Item {
                id: under

                y: about.y + Math.max(cover.height, about.height) + root.metrics.space5
                width: parent.width
                height: copies.height
                visible: root.metrics.upright && (root.view.next !== undefined || root.hasCopies)

                ReadButton {
                    width: parent.width - (copies.visible ? copies.width + root.metrics.space3 : 0)
                    height: copies.height
                }

                IconPill {
                    id: copies

                    anchors.right: parent.right
                    visible: root.hasCopies
                    metrics: root.metrics
                    focused: root.isFocused(1)
                    icon: {
                        switch (root.view.copies) {
                        case "missing":
                            return "download-simple";
                        case "pending":
                            return "x";
                        default:
                            return "trash";
                        }
                    }
                    onChosen: root.reader.choose(0, 1)
                }
            }
        }

        delegate: Item {
            id: cell

            required property int index

            width: GridView.view.cellWidth
            height: GridView.view.cellHeight

            CoverCard {
                width: cell.GridView.view.cardWidth
                metrics: root.metrics
                card: root.reader.edition, root.reader.bookAt(cell.index)
                focused: root.focused && cell.index === root.view.focus
                title: Words.book(card.name)
                onChosen: root.reader.choose(1, cell.index)
                onHeld: root.reader.chooseLong(cell.index)
            }
        }
    }

    TopShade {
        visible: root.metrics.upright
        metrics: root.metrics
        scrolled: books.contentY - books.originY
    }

    Header {
        reader: root.reader
        metrics: root.metrics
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
            if (!root.atTop)
                hints.push({
                    button: HintBar.Menu,
                    //: What can be done with a book.
                    label: qsTr("Options")
                });
            if (root.view.count > 0)
                hints.push({
                    button: HintBar.Accept,
                    label: root.atTop && root.view.button === 1 ? qsTr("Choose") : qsTr("Read")
                });
            return hints;
        }
    }
}
