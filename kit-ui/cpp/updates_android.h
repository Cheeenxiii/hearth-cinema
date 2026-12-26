#pragma once

#include "rust/cxx.h"

namespace hearth::kit {

// The methods of `Updates.java`, from any thread.
bool mayInstall();
void allowInstalling();
void install(rust::Str file);

} // namespace hearth::kit
