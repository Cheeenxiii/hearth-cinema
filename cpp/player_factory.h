#pragma once

#include <memory>

#include "rust/cxx.h"

namespace hearth::cinema {

class Player;
struct PlayerSetup;

std::unique_ptr<Player> newPlayer(PlayerSetup setup);

} // namespace hearth::cinema
