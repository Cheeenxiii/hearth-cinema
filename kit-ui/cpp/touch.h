#pragma once

class QObject;

namespace hearth::kit {

class Touch;

// Tells `Touch` whether the fingers or the keys of this window are used, and how
// the finger goes.
void watchTouch(QObject &window);

// Has the singleton of the view hear each press before the view does.
void tellPresses(Touch &touch);

} // namespace hearth::kit
