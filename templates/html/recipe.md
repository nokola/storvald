# HTML + JavaScript

A page that opens in any browser, with nothing to build and nothing to install.

## Steps

1. **Choose the simplest that does it**, and say which you took:
   - One `index.html` with its style and script in it, or beside it
     (`style.css`, `main.js`): for most small apps and games. It opens from the
     disk with a double click.
   - ES modules (`<script type="module">`) once the code wants more files. A
     browser loads those from a server only: `python -m http.server` or
     `npx --yes serve`.
   - Vite, TypeScript or a framework only when the person asked for it or the
     goals need it: `npm create vite@latest`. Needs Node.js.
2. **A game** draws on one `<canvas>` with `requestAnimationFrame`. Move things by
   the time since the last frame, not by a step a frame: screens run at 60, 120
   and more. Keep the rules in functions that draw nothing.
3. **An app** uses the browser's own elements (`button`, `input`, `dialog`): the
   keyboard and screen readers then work.
4. **Keep what a reload must not lose** in `localStorage`.
5. **Try it**: open it in a browser if you can drive one, at a phone's width
   too, and look for errors in the console. You can't: say that you didn't.
6. **`.storvald/run.txt`**:
   - from the disk: `start index.html` on Windows, `open index.html` on a Mac,
     `xdg-open index.html` on Linux;
   - with a server: the command that starts it.

## When the person wants to give it to others

A web page updates itself: everyone who opens it has the newest. GitHub Pages
shows a public repository's page for free (Settings, Pages, "Deploy from a
branch"). Ask before you make a repository on the web.
