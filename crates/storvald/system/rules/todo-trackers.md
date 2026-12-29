# A bigger task: offer a todo tracker

For a task that takes several steps, or will not end in this session.

## Offer one, and let the person choose

Before the first change, offer a tracker when the task has any of:

- steps that build on each other;
- work that goes past this session;
- decisions the person made, or still has to make.

Ask once, in one line, and name the file: "Start a tracker for this in
`docs/todo-windows.md`?" The person chooses.

- On "no", work without one. Do not ask again for this task.
- Start none unasked.
- A small task gets no offer: a fix, a rename, one page.

## When the person says yes

- Make it with the `make-todo` skill, beside the project's other
  `todo-*.md` files.
- One entry a step or a decision, each with what the person sees once it
  is done.
- Keep it true. Change an entry's status in the turn its work ends. A
  decision goes in with the person's own words.
- In a report, say what is left by pointing at the tracker.
