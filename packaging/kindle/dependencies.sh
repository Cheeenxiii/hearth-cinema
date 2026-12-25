#!/usr/bin/env bash
# Fetches the source of FBInk, which has the ink of a Kindle follow what is drawn: the
# program is built with it.
# Usage: dependencies.sh <directory to make>
set -euo pipefail

revision=c5235d1ba7d6b939924cca2508ec91f2e15eec03
directory=$1

git init --quiet "$directory"
git -C "$directory" fetch --quiet --depth 1 https://github.com/NiLuJe/FBInk "$revision"
git -C "$directory" checkout --quiet FETCH_HEAD
