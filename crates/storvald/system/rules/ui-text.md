# Text in a user interface: speak to the person, say it once

For every word a program shows: a button, a hint, an empty page, an
error, the text inside an empty field.

## Say who does what

Active voice, one person to another. The person then knows that they can
act, and what happens when they do.

- "Press Enter to start", not "Enter starts it"
- "Delete 3 files?", not "3 files will be deleted"
- "Cannot save file `C:\path\to\file.txt`. Disk is full", not "An error
  occurred while saving"

Passive is fine where nobody needs to know who did it: "Saved".

Name who or what a sentence is about. No "it", and no missing subject,
unless the same sentence names what is meant: "App is not responding.
Changes will show once app responds", not "Doesn't respond. Changes show
once it does".

## Leave out what they already know

Before a line goes in, ask who would miss it.

- "Claude works in this project's folder" tells nothing to someone who
  just opened the project.
- A title "Settings" needs no "Here you can change your settings" under it.
- Two texts that say the same become one. "Session name (leave empty to
  auto-name)" in the field needs no hint under the field.

## Short, in everyday words

- What the person wants to know comes first, the rest only if it fits.
- The same thing has the same name on every page.
- No word that only the code knows: a type, an error number, a file's key.
