Which page a `ChildPage` shows: the page's file, in the same folder. The page itself is made and handed over by the code.

```gogo partial
ChildPage preview page="preview_page.gogo", width=fill, height=fill,
    on:picked=BoxPicked
```

With the file named, the build checks the page that the code puts there, and the line can hear the page's signals (`on:picked=`). Without it, any page may go there.
