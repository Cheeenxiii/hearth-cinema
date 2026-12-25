#pragma once

class QWindow;

namespace hearth::kit {

// Shows the window of an application over the whole screen. On a phone or a
// tablet, the bars of the system stay over the pages, as `SafeArea` tells, and
// leave what `plays`. To call to show the window, and as that changes.
void takeStage(QWindow &window, bool plays);

} // namespace hearth::kit
