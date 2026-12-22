<!-- also: line MenuItem -->
What a right click opens, at the mouse. Written inside what it belongs
to, so each kind of row has its own.

```gogo
View page {
    Tree files width=240, height=fill {
        Menu {
            MenuItem text="New file", on:activate=NewFile
        }
        template TreeItem for_type=folder, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="New file here", on:activate=NewFileIn
            }
        }
        template TreeItem for_type=file, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="Rename", keys=F2, on:activate=RenameFile
                Divider
                MenuItem text="Delete", keys=Delete, on:activate=DeleteFile
            }
        }
        empty { Label text="No files" }
        repeat rows by $item.path {
            TreeItem type=$item.type, leaf=true, title=$item.title
        }
    }
}
```

- **The innermost Menu opens**: a right click on a file's row opens the
  file's, on a folder's row the folder's, and beside the rows the Tree's
  own. A finger held still does the same, and the keyboard's menu key
  and Shift+F10 open the one of what has the keyboard.
- **The handler gets the row's key**: `RenameFile` above is
  `Handler::RenameFile(ItemKey)`, `NewFile` is `Handler::NewFile`.
- **`keys=`** stands at the right of the words, and works on the row
  with the menu closed: F2 renames, Delete deletes. Never while a text
  is typed in.
- A press beside it or Escape closes it. Up, Down and Enter pick.
- The node it was opened on gets a line around it, or the look of your
  own `when menu_opened`. What is selected stays selected.

It holds `MenuItem`s, `Divider`s and a `repeat` of `MenuItem`s. What
opens beside a control on a tap is a `Popup`.
