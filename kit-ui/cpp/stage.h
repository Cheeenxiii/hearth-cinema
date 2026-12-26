#pragma once

class QWindow;

namespace hearth::kit {

// What the window shows. The numbers are those of `Stage.java`.
enum class Scene {
  Pages = 0,
  // It lies down on a phone.
  Film = 1,
  // It turns as the phone is held.
  Book = 2,
};

// What there is to show in the small window over the other applications: the
// numbers are those of `PictureInPicture.java`.
enum class Playback {
  Nothing = 0,
  Playing = 1,
  Paused = 2,
};

// Lets what plays go on in a small window of this shape, its width over its
// height, once the viewer leaves the application. Only phones and tablets have
// one.
void offerPictureInPicture(Playback playback, double shape);

// Shows the window of an application over the whole screen. On a phone or a
// tablet, the bars of the system stay over the pages, as `SafeArea` tells, and
// leave the other scenes. To call to show the window, and as the scene changes.
void takeStage(QWindow &window, Scene scene);

} // namespace hearth::kit
