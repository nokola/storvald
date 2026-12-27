Which `template` a row takes, where a List or a Tree has one for each sort of row: `type=folder` takes `template TreeItem for_type=folder`.

```gogo
List shelf width=240, height=120 {
    template ListItem for_type=head, $title="" {
        Label words text=$title, font_weight=bold, padding=6
    }
    template ListItem for_type=book, $title="" {
        Label words text=$title, padding=6
    }
    empty { }
    repeat rows by $item.id {
        ListItem type=$item.type, title=$item.title
    }
}
```

The item says which one: the code gives each its `type`.
