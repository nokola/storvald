# Godot

## Steps

1. **Find Godot 4**: `godot --version`, then where people keep it: Downloads,
   Program Files, Steam's `steamapps/common/Godot Engine`, `/Applications`. It
   is one file with its version in the name. Not found: ask the person where it
   is, or to get it from https://godotengine.org/download, and wait.
2. **Write the project's files as text**: `project.godot`, `.tscn` scenes, `.gd`
   scripts. `config/features` has the version you found. Let Godot write
   `.godot/` and the `.uid` files, and leave out of Git `.godot/` only.
3. **GDScript with types** (`var speed: float = 200.0`), unless the person asked
   for C#. One script a scene, beside it. Signals up, calls down. Move things in
   `_physics_process` by `delta`.
4. **Input** through actions in `project.godot`, not keys in scripts, so the
   player can change them.
5. **Let Godot read it** after each round of changes, and fix what it says:

   ```sh
   "<godot>" --headless --path . --import
   "<godot>" --headless --path . --quit-after 120
   ```

   The first imports pictures and scripts, the second plays 120 frames. Both
   print script errors and may still exit with 0: read what they print.
6. **`.storvald/run.txt`**: the program's whole path in quotes, then
   `--path .`. On Windows, `& "<path>" --path .`, for PowerShell. Another PC has
   it elsewhere: say so.

## When the person wants to give it to others

Exports need templates of the same version (Editor, Manage Export Templates) and
an `export_presets.cfg`. `--headless --export-release "<preset>" <file>` then
builds. Godot has no updates of its own: a store or itch.io's app does that.
