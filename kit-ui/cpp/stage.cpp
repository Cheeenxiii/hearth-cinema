#include "hearth-kit-ui/stage.h"

#include <QtGui/QWindow>

namespace hearth::kit {

void takeStage(QWindow &window, Scene) { window.showFullScreen(); }

} // namespace hearth::kit
