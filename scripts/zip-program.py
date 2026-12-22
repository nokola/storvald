#!/usr/bin/env python3
"""Puts a program in a zip of its own, under its plain name.

Usage: zip-program.py <program> <name in the zip> <zip>

Needed because one release holds every system's program, each under a name
of its own (`storvald-windows-x64.zip`), while a person who downloads one
wants `storvald.exe`. The program keeps its right to run on Linux and macOS,
which a browser drops from a file it downloads.

Storvald's update reads the same zip (crates/turbodot/src/updates/unzip.rs), and
reads only what this writes: one file, deflated.
"""
import sys
import zipfile

program, name, path = sys.argv[1:4]
info = zipfile.ZipInfo.from_file(program, name)
# Unix, so `unzip` and macOS read the right to run below.
info.create_system = 3
info.external_attr = 0o100755 << 16
with open(program, "rb") as file:
    data = file.read()
with zipfile.ZipFile(path, "w") as zip:
    zip.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
