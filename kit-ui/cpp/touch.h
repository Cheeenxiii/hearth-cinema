#pragma once

class QObject;

namespace hearth::kit {

// Tells `Touch` whether the fingers or the keys of this window are used.
void watchTouch(QObject &window);

} // namespace hearth::kit
