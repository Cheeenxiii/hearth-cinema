#include "hearth-kit-ui/memory.h"

#include <QtCore/QByteArrayView>
#include <QtCore/QtEnvironmentVariables>

namespace hearth::kit {

void freeMemoryAtOnce() { qputenv("QV4_GC_TIMELIMIT", "0"); }

} // namespace hearth::kit
