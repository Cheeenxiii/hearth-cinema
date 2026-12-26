pragma Singleton

import QtQuick

// What a page says of a title.
QtObject {
    function duration(minutes: int): string {
        if (minutes < 60)
            //: How long a film lasts, in minutes.
            return qsTr("%1 min").arg(minutes);
        //: How long a film lasts, in hours and minutes, such as 1h 5m.
        return qsTr("%1h %2m").arg(Math.floor(minutes / 60)).arg(minutes % 60);
    }

    function seasons(title: var): string {
        return title.seasons ? qsTr("%n season(s)", "", title.seasons) : "";
    }

    // As the pages of the kit have what they are about, from what Browser.titleAt()
    // or Browser.openedTitle() describes.
    function item(title: var): var {
        return {
            name: title.name,
            logo: title.logo,
            backdrop: title.backdrop,
            facts: [title.genre, title.year, title.minutes && duration(title.minutes), seasons(title)].filter(Boolean).join(" · "),
            // Of a series, the episode to watch next.
            lead: title.episodeName,
            summary: title.episodeSynopsis || title.synopsis,
            //: %1 is the names of the main actors.
            credits: title.actors ? qsTr("With %1").arg(title.actors) : "",
            progress: title.progress,
            //: How much of the film is left to watch.
            left: qsTr("%1 min left").arg(title.minutesLeft ?? 0)
        };
    }
}
