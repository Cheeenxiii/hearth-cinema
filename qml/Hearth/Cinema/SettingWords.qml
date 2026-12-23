import QtQml
import Hearth.Cinema

// What the settings and their values are called.
QtObject {
    function name(setting: int): string {
        switch (setting) {
        case Browse.Voices:
            return qsTr("Language of the voices");
        case Browse.Subtitles:
            return qsTr("Language of the subtitles");
        default:
            return qsTr("Size of the subtitles");
        }
    }

    // As Browser.settingAt() and Browser.valueAt() describe it.
    function value(described: var): string {
        if (described.language)
            return described.language.charAt(0).toLocaleUpperCase() + described.language.slice(1);
        if (described.original)
            //: The voices in the language in which each film was made.
            return qsTr("Original version");
        switch (described.size) {
        case Browse.Small:
            //: The size of the subtitles.
            return qsTr("Small");
        case Browse.Medium:
            //: The size of the subtitles.
            return qsTr("Medium");
        case Browse.Large:
            //: The size of the subtitles.
            return qsTr("Large");
        default:
            //: The viewer likes to have no subtitles.
            return qsTr("None");
        }
    }
}
