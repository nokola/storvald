When a task in a Markdown text is ticked: `- [ ] buy milk`. With this line the tasks of the text take a press, on the box or on the words.

```gogo
Document todo width=fill, height=fill, on:task_toggle=Ticked, text=rich"""
        - [ ] Buy milk
        - [x] Call Anna
    """
```

The handler carries the task: its place, whether it is done, and `write_into`, which writes that into the Markdown.
