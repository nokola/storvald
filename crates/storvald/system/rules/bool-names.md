# A yes-or-no name starts with a verb

For every name of a value that is true or false: a field, a local, a
parameter, a setting, a `$param` or a property word in a `.gogo` file.

## Lead with a verb

The name then says what `true` means, at each place it is read.

- `is_in_gesture`, not `in_gesture`
- `has_title_bar`, not `title_bar`
- `can_drag_pane_to_new_window`, not `pane_windows`

`is_`, `was_`, `has_`, `can_`, `must_`, `did_`, `do_` and `are_` all work.
Neighbours without a verb are no reason to leave it out.

## One common word may stand alone

A single everyday word that already reads as yes or no needs no verb:
`editable`, `visible`, `disabled`, `selected`.

Two words or more take the verb: `is_read_only`, not `read_only`.

## Names that exist stay

Rename one only when the person asks: a rename breaks everything that
uses the name.
