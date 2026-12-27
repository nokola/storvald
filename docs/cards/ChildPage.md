An empty box the program's code sets another page into: a child page.
The box says where that page goes, which page it is, and what this page
hears from it.

```gogo
View home {
    ChildPage welcome page="welcome.gogo", width=fill, height=fill,
        on:start_pressed=StartPressed
    Row bar valign=bottom, padding=16, spacing=8 {
        Button paint text="Paint"
        Button open text="Open"
    }
}
```

- **Where it shows.** The child page fills the box and is drawn at the
  box's place in the file: here the bar, written after the box, stays
  on top of it. A press on the bar is the bar's; a press beside it is
  the child page's.
- **`page=`** names the child page's file, in quotes: a page of the
  same folder. Code that sets a page of another file into the box does
  not compile. Leave `page=` out and the box takes any page.
- **`on:<signal>=<Handler>`** wires a signal of the child page to a
  handler of this page. The child page's file declares its signals in
  its `page` block: `page { signal start_pressed  View root { … } }`.
- **Empty until set.** The page's code sets the child page when it
  wants it and removes it when it is done. Until then the box draws
  nothing, takes no touch, and nothing of the child page is made.
- **`clip_contents=true`** cuts what the box's pages draw at the box's
  sides. Write it where a `page_transition` turns the pages in 3D beside
  a bar: a box that turns is drawn past the sides of its page.
- **`open_pages_inside=true`** keeps the pages that the child page opens
  in the box as well, so a title bar or a strip of tabs beside the box
  stays in reach. Without it they cover the whole window.
- **`visibility=gone`** or `space_only` on the box hides the child page
  with it.
- Write no boxes in it: it holds the child page alone.

In a page shown here, with no program behind it, the box is empty.
