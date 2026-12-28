A label for a box that the next page shows too, such as a person's photo in a list and on the person's page. Both pages write the same label. With `each page_shared_item { fly }` in an enter slot of the page that comes, the box flies from its place on the page that leaves to its place there.

```gogo
page_transition person {
    forward_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=person {
    Panel photo 48x48, background=#5B8CFF, page_shared_as=person_photo
}
```

- The box that comes starts at the other one's place, as large as fits inside it, and fades in. The other one flies the same way and fades out.
- The animation box is determined by what the node draws: a `Label` flies by the box of its text and an `Image` by the box of its picture, whatever room the node takes. A title that fills its row starts with its letters exactly on the name it flies from. A `Button` with `text=` and no body of its own flies by its text too, and its plate goes along.
- The label is on a box of two pages. A program in which one page alone carries it does not build.
- While its page leaves, the other box stays lit where it is, above both pages.
- Of several boxes with one label (each row of a list) the one in the item that was pressed flies. With no press on one of them, the one that flew last does, and else the first on screen: a tile that opens a list flies to the list's first row. Code names another with `host.ui.set_page_shared_item(node)`.
- At Back the box flies to the box it came from: write the `each page_shared_item` line in `back_enter` of the page under.
- No box of the label on screen: nothing flies.
