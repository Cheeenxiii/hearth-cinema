import QtQuick
import Hearth.Design
import Hearth.Kit
import Hearth.Reader

// What a series is, in a few words, from the bottom up.
Item {
    id: root

    // As `featured` of `src/bridge/view.rs` describes it.
    required property var featured
    required property WindowMetrics metrics

    component Line: UiText {
        width: root.width
        visible: text !== ""
        elide: Text.ElideRight
        metrics: root.metrics
    }

    Column {
        anchors.bottom: parent.bottom
        width: parent.width
        spacing: root.metrics.space3

        Line {
            // Beside the cover, long titles have little room in an upright window.
            textStyle: root.metrics.upright ? UiText.Title : UiText.Display
            wrapMode: Text.Wrap
            maximumLineCount: root.metrics.upright ? 3 : 1
            text: root.featured.series ?? root.featured.title ?? ""
        }

        Line {
            color: Tokens.textSecondary
            textStyle: UiText.Label
            wrapMode: Text.Wrap
            maximumLineCount: root.metrics.upright ? 2 : 1
            text: {
                const about = root.featured;
                const book = about.name ? Words.shortly(about.name) : "";
                //: How many books a series has.
                const books = !book && about.books ? qsTr("%n book(s)", "", about.books) : "";
                const genres = (about.genres ?? []).slice(0, 3).join(", ");
                const authors = (about.authors ?? []).slice(0, 2).join(", ");
                return [book || books, genres, authors].filter(Boolean).join(" · ");
            }
        }

        Line {
            textStyle: UiText.Body
            wrapMode: Text.Wrap
            maximumLineCount: 3
            text: root.featured.summary ?? ""
        }
    }
}
