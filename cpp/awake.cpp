#include "hearth-cinema/awake.h"

namespace hearth::cinema {

void Awake::keep(bool playing, const QString &title)
{
    if (playing == m_playing) {
        return;
    }
    m_playing = playing;
    if (playing) {
        hold(title);
    } else {
        release();
    }
}

} // namespace hearth::cinema
