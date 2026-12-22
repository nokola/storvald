The List or the Tree that Up, Down, Page Up and Page Down go to while this field is typed in: a search field whose results are picked without leaving it.

```gogo
Column width=240, spacing=6 {
    Input search placeholder_text="Find", unused_keys_to=results
    List results height=120, select=one {
        template ListItem $title="" {
            Label words text=$title, padding=6
        }
        empty { Label text="Nothing found" }
        repeat rows by $item.id {
            ListItem title=$item.title
        }
    }
}
```
