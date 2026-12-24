#!/bin/sh
# Prints the version of this commit's rules and skills. The program carries it
# (STORVALD_SET_VERSION), and both workflows that publish them say it.
exec sh scripts/count-changes.sh crates/storvald/system
