In a `when`: lays the rows of a List or the tabs of a Tabs out another way while this is so. The `layout` block in the List says how they lie at first.

```gogo
when screen.landscape {
    brushes.layout = Column
}

View page {
    List brushes width=fill, height=120 {
        template ListItem $title="" {
            Label words text=$title, padding=8
        }
        empty { }
        layout Row spacing=4 {
            repeat rows by $item.id {
                ListItem title=$item.title
            }
        }
    }
}
```

`Row`, `Column`, `Flow` and `Tiles` are the ways. A `template ListItem for_layout=Column` gives the rows another look for one of them.
