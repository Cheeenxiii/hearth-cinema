pragma Singleton

import QtQuick
import Hearth.Design

// The paper of novels and its ink. The light ones are not of the interface: they are
// those of a book.
QtObject {
    function colour(theme: string): color {
        switch (theme) {
        case "sepia":
            return "#f1e7d0";
        case "light":
            return "#faf8f3";
        default:
            return Tokens.bgBase;
        }
    }

    function ink(theme: string): color {
        switch (theme) {
        case "sepia":
            return "#3b3022";
        case "light":
            return "#1c1b19";
        default:
            return Tokens.textSecondary;
        }
    }
}
