# Svelte + TypeScript

SvelteKit, built into plain files that any web server can hold.

## Steps

1. **Node.js 22.17 or newer**: `node --version`. Not there: ask the person to get
   it from https://nodejs.org, and wait.
2. **Make it in the project's folder**, which has files already:

   ```sh
   npx --yes sv@latest create . --template minimal --types ts --add sveltekit-adapter="adapter:static" vitest="usages:unit" --install npm --no-dir-check
   ```

   It writes over `.gitignore`: put back the lines that were there. Delete
   `src/lib/vitest-examples`.
3. **Svelte 5 only**: `$state`, `$derived`, `$props`, `onclick={…}`, snippets. Much
   of what you remember is Svelte 4 (`export let`, `$:`, `on:click`, `<slot>`),
   and the project refuses it. Look up what you aren't sure of: each page of the
   docs is there as text, such as
   `https://svelte.dev/docs/svelte/$effect/llms.txt`.
4. **What the program knows** goes into `.ts` files that show nothing, each with
   a test beside it. State that several components share: a `.svelte.ts` file.
5. **A game** draws on one `<canvas>`: start `requestAnimationFrame` in an
   `$effect`, and stop it in what the effect returns. Move things by the time
   since the last frame, not by a step a frame: screens run at 60, 120 and more.
6. **An app** uses the browser's own elements (`button`, `input`, `dialog`): the
   keyboard and screen readers then work. What a reload must not lose goes into
   `localStorage`.
7. **Check it**: `npm run check`, `npm test`, `npm run build`. Then open it in a
   browser if you can drive one, at a phone's width too. You can't: say that you
   didn't.
8. **`.storvald/run.txt`**: `npm run dev -- --open`. A saved file shows at once
   while it runs: tell the person.

## When the person wants to give it to others

`npm run build` makes the folder `build`, for any web server. A web page updates
itself: everyone who opens it has the newest. On GitHub Pages it lies under
`/<repository>`, which SvelteKit must be told (`paths.base`). Ask before you make
a repository on the web.
