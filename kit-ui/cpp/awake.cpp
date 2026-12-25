#include "hearth-kit-ui/awake.h"

namespace hearth::kit {

Awake::Awake(const QString &application) : m_application(application) {}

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

} // namespace hearth::kit
