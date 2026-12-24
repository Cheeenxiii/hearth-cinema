#pragma once

#include "rust/cxx.h"

namespace hearth::cinema {

// The answers of `Drives.java`, from any thread.
rust::Vec<rust::String> drives();
bool canReadDrives();
bool canAskForDrives();
void askForDrives();

} // namespace hearth::cinema
