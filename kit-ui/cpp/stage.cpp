#include "hearth-kit-ui/stage.h"

#include <QtGui/QWindow>

namespace hearth::kit {

void takeStage(QWindow &window, bool) { window.showFullScreen(); }

} // namespace hearth::kit
