#pragma once

#include <memory>

#include "rust/cxx.h"

namespace hearth::cinema {

class Browser;
struct BrowserSetup;
class Linker;
struct LinkerSetup;
class Player;
struct PlayerSetup;

std::unique_ptr<Browser> newBrowser(BrowserSetup setup);
std::unique_ptr<Linker> newLinker(LinkerSetup setup);
std::unique_ptr<Player> newPlayer(PlayerSetup setup);

} // namespace hearth::cinema
