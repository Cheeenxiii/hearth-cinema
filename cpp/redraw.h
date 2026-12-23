#pragma once

#include <QtCore/QObject>

namespace hearth::cinema {

// Carries libmpv's call for a new picture, which comes from any of its
// threads, to the surface. Queued, it is dropped with the surface.
class Redraw : public QObject
{
    Q_OBJECT

Q_SIGNALS:
    void due();
};

} // namespace hearth::cinema
