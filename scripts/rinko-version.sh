#!/bin/sh
# Prints the version of this commit's Rinko, which carries the source of its
# player.
exec sh scripts/count-changes.sh crates/rinko crates/rinko-player
