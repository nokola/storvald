# Unreal

Much of an Unreal project is in binary files (`.uasset`, `.umap`) that you can't
write. You write C++, settings and Python for the editor; the person, or a script
you run in the editor, makes the rest. Tell the person that before you start.

## Steps

1. **Find the engine**: on Windows
   `%ProgramData%\Epic\UnrealEngineLauncher\LauncherInstalled.dat` lists each one
   (`UE_5.x`) with its folder; on a Mac, `/Users/Shared/Epic Games`. Not found:
   ask the person to install it with the Epic Games Launcher, and wait: it is
   tens of gigabytes. C++ also needs Visual Studio's "Game development with C++",
   or Xcode.
2. **Start from one of the engine's own templates**: copy a folder of its
   `Templates/` (`TP_Blank`, `TP_ThirdPerson`, …) that fits the game, and rename
   it in the `.uproject`, in `Source/` and in `Config/DefaultEngine.ini`. It has
   the maps you could not write.
3. **The rules in C++**, their numbers as `UPROPERTY(EditAnywhere)`, so the person
   changes them in the editor. Blueprints for looks alone.
4. **Build it from the command line**, and fix what it says:
   `Engine/Build/BatchFiles/Build.bat <Name>Editor Win64 Development -Project="<whole path of the .uproject>" -WaitMutex`.
   The first build takes many minutes: run it in the background and say so.
5. **Things in a level** through a Python script of yours, in the engine's
   `UnrealEditor-Cmd <.uproject> -run=pythonscript -script=<file>`, with the
   plugin "Python Editor Script Plugin" on.
6. **Git**: `Binaries/`, `DerivedDataCache/`, `Intermediate/` and `Saved/` stay
   out. `.uasset` and `.umap` go in through Git LFS, set up before the first
   commit.
7. **`.storvald/run.txt`**: `& "<engine>/Engine/Binaries/Win64/UnrealEditor.exe" "<whole path of the .uproject>" -game -windowed`.

## When the person wants to give it to others

`RunUAT BuildCookRun` packs it. Unreal has no updates of its own: a store does
that.
