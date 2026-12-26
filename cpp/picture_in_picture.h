#pragma once

#include "rust/cxx.h"

namespace hearth::cinema {

// Lets a film that plays go on in a small window of this shape, its width over
// its height, once the viewer leaves the application, with a button that these
// words name. `film` is as in `PictureInPicture.java`, and `hasPicture`
// tells that it is loaded. Only Android does so.
void offerPictureInPicture(::rust::i32 film, bool hasPicture, double shape,
                           ::rust::Str play, ::rust::Str pause);

// Puts the film that was last offered in the small window.
void enterPictureInPicture();

} // namespace hearth::cinema
