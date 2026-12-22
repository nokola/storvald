The address that a press on a `Run`'s words opens, in the person's browser or mail program: `https://`, `http://` or `mailto:`.

```gogo
Label help text=rich"More in the [guide](guide)." {
    Run guide url="https://example.com/guide", underline=true
}
```

With `on:activate=` too, the code hears the press first and can keep the address from opening (`event.prevent_default()`).
