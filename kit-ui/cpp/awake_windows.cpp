#include "hearth-kit-ui/awake.h"

#include <windows.h>

namespace hearth::kit {

void Awake::hold(const QString &)
{
    SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
}

void Awake::release()
{
    SetThreadExecutionState(ES_CONTINUOUS);
    // The time before it turns off starts now.
    SetThreadExecutionState(ES_DISPLAY_REQUIRED);
}

} // namespace hearth::kit
