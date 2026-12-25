pragma Singleton

import QtQuick

// What several pages say of an album.
QtObject {
    function title(album: var): string {
        if (album.title !== undefined)
            return album.title;
        //: Songs that belong to no album.
        return album.count > 0 ? qsTr("Other songs") : "";
    }

    function artist(album: var): string {
        if (album.artist !== undefined)
            return album.artist;
        return album.title !== undefined && album.several ? qsTr("Various artists") : "";
    }

    // In a few words.
    function length(seconds: real): string {
        const minutes = Math.max(1, Math.round(seconds / 60));
        const hours = Math.floor(minutes / 60);
        if (hours === 0)
            //: How long an album is, in minutes.
            return qsTr("%1 min").arg(minutes);
        //: How long an album is, in hours and minutes.
        return qsTr("%1 h %2").arg(hours).arg(String(minutes % 60).padStart(2, "0"));
    }

    function about(album: var): string {
        if (album.count === undefined)
            return "";
        const songs = qsTr("%n song(s)", "", album.count);
        return [album.year, songs, length(album.length)].filter(Boolean).join(" · ");
    }
}
