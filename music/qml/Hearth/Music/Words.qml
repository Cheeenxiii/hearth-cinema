pragma Singleton

import QtQuick

// What several pages say of an album, of a playlist, and of the server.
QtObject {
    function title(album: var): string {
        if (album.title !== undefined)
            return album.title;
        //: Songs that belong to no album.
        return album.count > 0 ? qsTr("Other songs") : "";
    }

    function playlist(playlist: var): string {
        if (playlist.title !== undefined)
            return playlist.title;
        //: The songs that the listener added to their list.
        return playlist.count > 0 ? qsTr("My list") : "";
    }

    function songs(count: int): string {
        return count > 0 ? qsTr("%n song(s)", "", count) : "";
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

    // Who made it, when, and how long it is.
    function about(album: var): string {
        if (album.count === undefined)
            return "";
        // A line does not end between a number and what it counts, nor start by a dot.
        const counts = [songs(album.count), length(album.length)].map(count => count.replace(/ /g, "\u00a0"));
        return [artist(album), album.year, ...counts].filter(Boolean).join("\u00a0· ");
    }

    // Why the server that is linked does not give its music.
    function trouble(trouble: string): string {
        switch (trouble) {
        case "untrusted":
            return qsTr("The certificate of this server cannot be trusted.");
        case "starting":
            return qsTr("The server is starting. Try again in a moment.");
        case "no-server":
            return qsTr("There is no music server at this address.");
        case "refused":
            return qsTr("The music server asks you to sign in again.");
        case "forbidden":
        case "no-tokens":
            return qsTr("The server doesn't let applications in with this account.");
        case "failed":
            return qsTr("Something went wrong on the server. Try again.");
        default:
            return qsTr("The music server isn't answering.");
        }
    }
}
