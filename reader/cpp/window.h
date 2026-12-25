#pragma once

#include <QtCore/QTimer>
#include <QtQuick/QQuickView>

#include <memory>

#include "hearth-kit-ui/awake.h"

namespace hearth::reader {

class Reader;
struct ReaderSetup;

// The only window, over the whole screen.
class Window : public QQuickView
{
    Q_OBJECT

public:
    // The reader must outlive the window.
    explicit Window(Reader &reader);

    // What loads the view.
    QQmlEngine &viewEngine() { return *engine(); }
    // False when the view cannot be loaded.
    bool open();

protected:
    // Sees every finger before the view does, which may give it to anything.
    bool event(QEvent *event) override;

private:
    void stayAwake();

    Reader &m_reader;
    kit::Awake m_awake { QStringLiteral("Hearth Reader") };
    // Runs while a page may still be read.
    QTimer m_attention;
};

std::unique_ptr<Reader> newReader(ReaderSetup setup);
std::unique_ptr<Window> newWindow(Reader &reader);

// Has the memory of a page given back to the system as soon as it is freed: the
// allocator would keep it for later, as much as all the pages take at once. Must
// come before the threads.
void giveMemoryBack();

} // namespace hearth::reader
