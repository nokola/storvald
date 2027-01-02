When a link in a text is pressed that the code put there: a Markdown link, on a Label or a `Document`. The handler carries which link: `Handler::LinkPressed(link)`.

```gogo
Document notes width=fill, height=fill, on:run_activate=LinkPressed,
    text=rich"Read [what is new](https://example.com)."
```

After it, TurboDot opens an address that starts with `https://`, `http://` or `mailto:`, unless the handler says not to (`event.prevent_default()`). `link_url` has the address of any other.

Tab goes from link to link, and Enter presses the one it is on. A link that the file writes itself is a `Run`, with its own `on:activate=`.
