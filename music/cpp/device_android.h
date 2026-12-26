#pragma once

#include "rust/cxx.h"

#include <cstdint>

// The methods of `DeviceSongs.java`, from any thread.
namespace hearth::music {

// Empty when the application may not know them.
rust::String readDeviceSongs();
// Empty when there is none.
rust::Vec<std::uint8_t> deviceCover(rust::Str path, std::uint32_t width);
void askForDeviceSongs();

} // namespace hearth::music
