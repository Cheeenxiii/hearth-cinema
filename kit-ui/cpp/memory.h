#pragma once

namespace hearth::kit {

// Has QML free its memory at once, and not a few milliseconds at a time. When a
// step runs out of time before it has done anything, as on a slow device, Qt
// crashes on the next component it loads (QTBUG-138621). To call before the
// first view is made.
void freeMemoryAtOnce();

} // namespace hearth::kit
