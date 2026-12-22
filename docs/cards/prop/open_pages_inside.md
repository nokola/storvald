With `open_pages_inside=true` a page that is opened from the page in a `ChildPage` opens in that box too. What is beside the box stays: the tabs over it, a side pane.

```gogo
ChildPage content width=fill, height=fill, open_pages_inside=true
```

Without it, the new page covers the whole window.
