# Changelog

What changed in Storvald for the people who use it, newest first.

## 0.7.4

- **Projects lie side by side in one window**: drag a project's tab to a side of the window and
  let go where the mark shows. Each project keeps its own tabs in the title bar, and both work
  on: two chats, two running apps. Ctrl+P, Ctrl+W and Ctrl+Tab go to the project you pressed
  last. Storvald starts with the projects as you left them.
- **Two buttons at the right end of the tabs open a new chat and a new terminal**, in the group of
  tabs you are in. They stay in view when the tabs do not fit.
- **A ring turns on a project's tab while Claude works in one of its tabs**, in the place of its
  letter: in a chat or a session in a terminal, also while you are in another project.
- **In "Working on", a session's icon shows what it does**: a ring turns while Claude works, and a hand
  waves while Claude waits for your answer. A screen reader says it in words.
- **A small effect plays beside a command that runs for more than two seconds**, in place of its
  ring, with a title: a vault that opens, a modem that dials, a radar. There are 63, and another one
  comes every 20 seconds or more. A PC set to show fewer animations keeps the ring.
- **Your own bullet in a text can be wide**: `template Bullet for_type=busy, width=72` in a `Document`
  moves the item's words right of it, so a small drawing fits there.
- **Terminals are in "Working on"**, beside the sessions, and "+ New terminal" stands under "+ New
  session". For a session in a terminal, type `claude` there: the terminal's row then shows the
  session's name and what it does. Closing Storvald no longer asks about a `claude` you typed that
  only waits for you.
- **"+ Create" in a project's tree asks what you want to make**: say it in your own words, or pick
  a menu, a level, a character or an effect for a game, or a screen, an icon or an animation for an
  app. A pick writes a sentence for you to change. "Start with Claude" then opens the chat in that
  tab's place.
- **Auto-build builds only while no session works in Storvald's sources**: a build that runs ends
  when one starts to work, and a chat that asks you something counts as working. A press on Build
  builds at any time.
- **Home shows your recent projects as boxes**, each with the letter and color of its tab. The X on a
  box takes the project off the list, closes its tab and deletes nothing: press Undo beside "Removed
  from list.", or Open Existing later.
- **Fixed: tabs stayed scrolled after the window grew**, so the first ones, Home too, were out of view
  with room for them at the right. Lists and texts no longer show empty room past their end either.
- **Storvald is darker, with purple buttons and links.** For the look of before, open Settings: pick
  "Dark gray" under "Background" and the blue under "Accent color".
- **Pick how tabs look, in Settings**: "Project tabs" and "File tabs" have a subtle edge or one in the
  accent color.
- **Bold words are Roboto's own bold letters**, in tabs, titles, chats and `.md` files. Before, they were
  the regular letters drawn thicker.
- **Bold words inside a text are in your font family's bold file**, where the font is a `font_family`:
  in a `Document`, and in text your code writes with `set_rich`. Words that a `when` turns bold push
  nothing there either: no other tab, no word to the next line, no word after a link.
- **Fixed: a link that turns bold pushed the words after it in an item of a list**, and a wrapped text
  with a bold or italic word in it could break its lines elsewhere as it turned bold.
- **Fixed: in a preview of a page with a font of its own, bold text showed in regular letters.**
- **Fixed: a preview of a page with no font, and most examples in the docs, showed in a code font.** They
  show in Roboto. In an app of your own, a page with no font is in the font of your pages' `theme`,
  no longer in the first one by name, which could be a bold one.
- **Pick an accent color in Settings**: eight colors for buttons, links and what you pick. A press
  shows it in every window at once.
- **An app of your own can change its accent color while it runs**: `host.nav.set_accent(color)`
  colors all that says `accent` in its pages, and gogo's switches, sliders and marks.
- **Fixed: `alpha($color, 0.3)` in a widget of your own drew the full color** when the page gave the
  widget `surface`, `panel`, `border`, `text` or `text_muted`.
- **Type a zoom level in Settings**: click its percent and type any other. "Reset" beside it brings
  100 % back.
- **Fixed: after an update, chats and terminals could show nothing more of what runs on in them**,
  when the new window was there before the old one had quite left.
- **Fixed: a terminal's cursor stood a line lower each time you came back to its tab**, and the
  shell answered Enter with an empty line.
- **Fixed: "Folder names in tabs" shows the names as you turn it on**, not after you picked another
  project.
- **Fixed: zoomed tabs ran under the buttons beside them**, when many were open.
- **Drag a row out of "Project" to where you want its tab**: a file, a chat, a terminal, a running
  app, "+ New terminal", "+ New session" or "+ Create". Its name follows the mouse and the panes show
  where it opens, in another project too. Let go outside Storvald, and it gets a window of its own.
  Esc gives up, and so does letting go over the window's title, as a line under the name says.
- **A row you drag out of Storvald goes along as a window**, with its icon and name in the title
  (Windows). A terminal or a session starts only when you let go.
- **A tab or a row dragged out opens a smaller window**: at most half as wide and half as high as the
  screen. Drag its edge for more.
- **Rows of your own lists can be dragged out too**: `on:drag_out=` on a `List` or a `Tree`, and
  `host.drag_as_pane(key, DragLabel { name: "main.rs", icon: None, hint: "Esc to cancel" })` in its
  handler, open a row in a `Dock` where it is let go.
- **Fixed: a tab you dragged in from another window was lost** when you let go of it beside an empty
  place.
- **The widths you set stay as you close what lies beside them**: one neighbor takes the room, the
  left one first, and a file opened beside another gives its room back. A project's tree keeps its
  width. The same in a `Dock` of your own.
- **No empty place stays beside an open file**: close the chat or the file at its left, and the other
  one has the room. "Press a file to open it here." shows only with nothing open.
- **"Project" keeps its width where you drag it**, beside a chat or to a side of the window. Before, it
  took half of the chat. The same for any pane with a `width=` in a `Dock` of your own.
- **A press beside a scroll bar's thumb scrolls a page towards it**, and on while you hold it. It no
  longer jumps to that place. The same in a gogo page of your own.
- **Fixed: Storvald closed at every start** once two Claudes had held one conversation.
- **Fixed: a chat said "Storvald's keeper of programs ended" when Claude read a large picture**, and
  your next message started a second Claude beside the first, which worked on unseen. A chat or a
  terminal that loses its keeper for a moment now goes on by itself.
- **An update leaves no `storvald.old.exe` behind**: the version before is deleted once it has ended.
  "Go back to the version before" is gone from Settings.
- **The mouse shows a hand over a button**, as over a tab and a link, and over the choices and
  drop-downs over a preview.
- **Fixed: a thin dark line in a tab, before its icon**, at sizes such as 160 %. The same in a gogo
  page of your own: a picture that fills its box now reaches the box beside it at every size.
- **Fixed: a circle in the middle of another was a pixel off** at sizes such as 125 % and 150 %, in
  every gogo page. One that moves glides now, where it went from pixel to pixel.
- **An app of your own with a canvas or a 3D world that fills its window repaints only what changed
  over it.** One small button that pulses there made the graphics card paint all of it in every
  frame.
- **F12 turns on debug mode**: the parts of a window that Storvald repaints flash. A `.gogo` file
  and a terminal keep F12 for themselves. An app of your own has the same with
  `host.nav.set_debug_painting(…)`, or started with `--debug-flash-repaints`.
- **All that Claude does between two messages is one line in a chat**: "Running 3 commands 34s", then
  "Ran 5 commands, read boss.rs · 1 failed". A ring turns beside it while something runs, then a dot
  says how the last one ended: green, or red when it failed. Chats from before have it too.
- **Press that line to see each step** in a list beside it, over the chat, so nothing in it moves.
  Press a step to see all of its command, with Copy, and what it wrote or changed. Esc goes one step
  back. More than 400 lines open in a tab beside the chat, where you can search them.
- **"3 background tasks" stands under a chat's last words** while commands or agents work beside
  Claude, also once Claude's turn is over. Press it to see what each does, or to stop one. "Agents: 0 ·
  Tasks: 3" under the message opens the same list, which no longer pushes the message box up.
- **Press a background task to see its command and what it has written so far.** New lines come as it
  writes them. "Open all it wrote" shows a long text in a tab beside the chat. Its row says since when
  it works, and for how long: "Since 06:45 · 1h 2m 3s".
- **A command that Claude sends to the background keeps its ring in the list of steps** until it ends,
  with "in the background" and its time. Then its dot says whether it worked.
- **Fixed, in a gogo page of your own: typing went nowhere** after code took away the row that had the
  keyboard and gave the keyboard to another control at once.
- **Copy and Run stand in the corner of the commands Claude gives you** in a chat. Run types them into
  a terminal beside the chat, in the project's folder, and stops at the first one that fails. Other
  code has Copy.
- **Each example in gogo's docs shows what it draws**, beside its code, or under it in a narrow
  pane. You can press and hover it, and its animations play. Press Copy to copy the code. What an
  error means, under the preview of a `.gogo` file, shows the same way: each wrong example has the
  compiler's words beside it. Every color and style an example names is in it, so a copy works in
  your own project. Its `accent` is the accent color you picked in Settings.
- **gogo code in a Markdown file shows what it draws**, as the docs do. In a chat, press Preview
  beside the code; Hide takes it away. Both find your project's files and pictures, its colors and
  styles too where the code does not say `uses`, and say what is wrong with its line.
- **In a gogo page of your own, you say what a block of code in a `Document` shows**:
  `template CodeBlock for_type=sh { Row { … } }` holds a `CodeLines`, where the code goes, and your
  buttons beside it or a picture under it. The code of a press gets the block's text, and
  `on:change=` on the template's line hears each block that comes into view.
- **In a gogo page of your own, a `Document` has its text on its line**: `text=rich"""…"""` is
  Markdown, with headings, lists and blocks of code, and `text="…"` is plain text. A text that your
  code writes takes its place. Each `Document` in gogo's docs now shows the text of its example.
- **Fixed: the rest of a chat showed as one block of code** after a message of Claude's with a block
  of code inside gogo code.
- **Fixed: the colors of a Markdown file turned wrong after gogo code with a Markdown text in it**,
  where that text had a block of code of its own.
- **Fixed, in a gogo page of your own: words that fold ran over what is under them** in a box with a
  written width in a wider one (`Column width=200`), and in a box with `width=fill` in a `Flow`.
- **Your own bullets in a `Document` of a gogo page**: `template Bullet for_type=worked { … }` shows
  a dot, a picture that plays or a button in place of the bullet of each item that starts
  `- [worked]`. In code the name is a type: `Bullet::Worked`.
- **Ctrl+F in a chat finds words in what was said**, as in a file: Up and Down, or Enter and
  Shift+Enter, go from one place to the next.
- **Ctrl+F pressed twice finds words in all files of your project.** The box for it is over the
  project's tree at all times. Lines show in the tree's place as you type, but none of files that Git
  ignores. Click one to open its file there; Down and Enter do it without the mouse. Esc brings the tree
  back, and the next Esc leads back to where you were. Ctrl+Shift+F goes to the box at once. Where
  nothing finds, as in a terminal, the first Ctrl+F says where the second one leads; an editor that
  fills the terminal and an app that runs live keep Ctrl+F.
- **An app of your own can take the keyboard from every control**: `host.unfocus()`, for a page with
  nothing to type in.
- **A chat has empty room under its last line**, and the animation beside what Claude does starts
  further right than Claude's words, so you see it at once.
- **A tab no longer lights up in a rectangle as you press it**: it opens at once. The same for a
  `Tab` in a gogo page of your own, where `when held` still gives a press a look.
- **A button in a project's upper left corner hides its tree**, and shows it again: more room for
  files when two projects share a window. It is lit while the tree shows.
- **The build says when a box does not fit** where a gogo page puts it: "the Image is 16 wide,
  and its Button has room for 14: 32, less a padding of 8 and 8 and a border of 1 on each side".
- **In a gogo page of your own, a pane can keep its place**: `can_drag=false` on a `Pane`. And
  `on:reselect=` on a `Dock` hears a press on the tab that is picked already.
- **Tabs have a new look**: sheets with slanted sides that overlap, the picked one on top and
  running into its page. Projects' tabs in the title bar are larger; a picked file's tab has a
  blue upper edge. A tab opens as you press it, not as you let go, and the mouse shows a hand
  over it. A project's tab has the first letter of its name, on a color of its own. Over the
  tabs there is always room to move the window by. Pages, strips and buttons have new colors to
  go with them.
- **A small animation plays under a chat's last words while Claude works**, with a line of its
  own and what Claude does: "Fishing for the cause… Thinking 2s", "Juggling options… Writing
  3s". Another one takes its place every few seconds. Steps that run show without one. The line
  is part of the chat: it moves out of view as you scroll back. Before, the line said "Claude is
  thinking…" and stayed.
- **In a gogo page of your own, one word plays a picture that moves**: `is_playing=true` on an
  `Image`, for as long as the Image shows. A row turns it on by its item, a `when` and code too.
- **In a gogo page of your own, a button centers what it holds**, as it centers its `text=`: a
  picture, a label, a row of both. `halign=left` puts it at the start again, as in a menu's row.
- **The line under a chat says how long each step has taken**: "Thinking 2s", "Compacting… 23s".
  While Claude compacts, one animation plays until Claude is done.
- **In a gogo page of your own, what belongs to an item of a list moves in with it** in a
  `Document`: a block of code, a second paragraph. And `code_block font_size=` in a `text_theme`
  says how large the letters of a block of code are.
- **In a gogo page of your own, a block of code can be one link** in a `Document`: write the link
  after the block's language, `` ```diff [48 more lines](all.diff) ``. And
  `host.ui.runtime.keep_view_still(…)` keeps what shows in its place as code writes a longer
  text.
- **Fixed, in a gogo page of your own: a `Document` left out lines that lay in its padding.**
- **Fixed, in a gogo page of your own: a picked tab kept the look of the others**, where
  `when selected` in `template Tab` changes the template's own box.
- **A chat's tab shows what Claude does**: a ring turns in the place of Claude's icon while
  Claude is at work, and a hand waves while Claude waits for your answer.
- **"Show in Explorer" in the menu of a file or a folder**, in Finder on a Mac, in the file
  manager on Linux. "Copy path" is beside it, over "New file".
- **An animation knocks beside what Claude asks** until you answer, in line with the words and
  buttons under it.
- **Esc in a chat no longer stops Claude at once.** The first Esc shows "Press Esc again to
  stop, any other key to dismiss", and the second one stops Claude. The "Stop" button stops at
  one press, as before.
- **Esc held down goes back once**, in Storvald and in every TurboDot program. Before, it
  closed one page after another for as long as you held it.
- **In a gogo page of your own, a button can stand after the last tab** of a `Dock`: write it in the
  block of `template TabBar`, where `when selected` is for the group of tabs in use and `gap fill`
  before the button puts it at the right end. `template
  TabBar` is the new name of a Dock's `template Tabs`: rename it in your pages.
- **For a TurboDot program: a page can hear the next key, whichever it is**, before the field
  that is typed in: `host.ui.hear_every_key_first(true)`.
- **A queued message shows its pictures small**, beside its words, where it said "(1 picture)":
  press one to see it large. **Edit** beside "Remove" puts the message back into the box, words
  and pictures; Claude gets it when you send it again.
- **Pictures of a message you did not send are kept**, as its words are: after a restart they
  are over the chat's box again.
- **An arrow over a chat's last lines jumps to its end**, while you read further up.
- **Fixed: of two pictures dropped on a chat at once, one could show twice** and the other was
  lost.
- **Fixed, for a gogo page of your own: an anim in a row of a `repeat` moved nothing**, played
  with `on:show=`, `on:activate=` or a `transition`. Each row now moves its own boxes.
- **Fixed, for a gogo page of your own: a `Gradient` with your theme's colors drew nothing**
  (`stops=[$top, $foot]`).
- **Fixed: a message Claude did not have yet was lost when Storvald closed**: one you sent
  while Claude Code was still starting, or one that said "Queued". The next start has it in
  the chat's box, for you to send.
- **Any pane moves into another project's panes** (Windows): a file, a chat, a terminal,
  your app in Run live, the pane "Project". Drag the tab out, hold its window over the other
  project's panes or over a file's window, and let go where the mark shows. A file keeps what
  you typed, your caret and your place; Claude and your programs work on. The pane stays its
  own project's: its row is in that project's tree, where a press shows you the pane where it
  is, and a link in it opens that project's file. Close the project, and Storvald saves what
  you typed in its panes and closes them with it.
- **While panes of several projects lie together, each tab names its project**, also the tab
  "Project". With one
  project's panes, no tab does.
- **Ctrl+P finds files of every open project**, each with its project's name before its
  folder ("storvald/perf/ui"). Those of the project you are in come first among files that
  match alike. It works everywhere: on Home, in Settings, in a pane's own window, in a
  terminal and over your app in Run live. The file opens where you are, or shows where it is
  open already. Before, Ctrl+P knew one project's files, and did nothing on Home and in a
  terminal.
- **Storvald starts with every pane where you left it**, whichever tab is picked: a file of
  one project among another's, and each pane in its own window. Before, a pane's window came
  back once you picked its project's tab.
- **A file opens in one place, whichever project's tree you press it in**: in the same window,
  among the tabs you used last there. The trees stay in view, also one that shares its tabs
  with files. Before, the file could open in another window.
- **A press on the row of a file, a chat or a terminal whose pane is in a window of its own
  brings that window to the front.** Before, the press showed nothing while the window lay
  behind others.
- **The pane "Project" in a window of its own goes on showing its project while another
  project's tab is picked.** Before, a terminal that had ended kept its row there, and the
  sessions said what they did when you left the tab.
- **A file in a window of its own stays on the screen when you pick another project's tab.**
  Before, the windows of a project's panes left the screen with its tab.
- **A tab dragged out of its strip is a window at once** (Windows): it follows the pointer and
  lands where you let go, also between the tabs in another window's title bar. Along its
  strip the tab changes its place. Before, the tab had to leave the whole window. A
  project's tab leaves its strip the same way; Home's tab stays.
- **A pane's window has one row on top: its tabs, then the window's buttons.** The bar no
  longer repeats the pane's name over its tab. Drag the window by the free room beside the
  tabs.
- **The taskbar names a pane's window by its pane**: "notes.txt - Storvald", where each such
  window said "Storvald".
- **In a gogo page of your own, a `Dock` writes the title bar of its panes' windows**: a
  `template TitleBar { … }` in the Dock, with your own buttons. A `PaneTabs` line in it is
  where the window's tabs sit. Without the template the window has a plain bar.
- **In a gogo page of your own, a `Dock` takes the panes of another page**: with
  `on:pane_from_outside=` on its line, a pane's window held over it shows where the pane
  lands, and your code moves the pane when you let go (Windows).
- **A project you closed opens as you left it**: its open files, its tree, the sizes of its
  panes, and each pane you gave a window of its own.
- **A project's tab closed in a window of its own goes back to Storvald's first window**,
  after the tabs there, as the tabs do when you close that window. Close the tab there to
  close the project.
- **Drag a pane's tab out of a project and the pane gets a window of its own**, for another
  monitor: a file, a terminal, a chat, the project's tree. The window follows the pointer
  until you let go (Windows): over another such window, the two panes share it. Its close
  button puts the pane back among the project's panes.
  The window has Storvald's title bar in the place of Windows' own, with the pane's icon
  and name.
  Drag the window by that bar, or by its pane's tab, back over the project to put the pane
  back: the project shows where it lands, and the held window is see-through meanwhile. A
  window that holds several panes side by side lands whole.
  Storvald opens the window again at its next start, where you left it. When that monitor
  is gone, the window opens on one that is there.
  The window shows while its project's tab is the picked one. The last pane of a project
  stays in it. In a gogo page of your own: `can_drag_pane_to_new_window=true` on the `Dock`'s line.
- **Drag a project's tab out of the strip and it gets a window of its own**, which follows
  the pointer until you let go (Windows). The project goes on as it is: its files, its
  terminals, its chats. Close that window and its tabs go back to Storvald's first window.
  Let go of it over another window's tabs and its tabs join them, where the pointer is:
  a line shows that place while you hold the window there, and the held window is
  see-through meanwhile. A window with one tab moves by that tab too: drag it back over
  the strip.
  A window that is open when you close Storvald opens again at the next start, where it was.
  Right-click a tab for **Move into new window**; in that window, also **Move back to main window**.
- **A page moves, alive, into a box of another page, in any window**
  (`host.nav.move_child_page_here`): its scroll place, its text and its child pages come
  along. `on:drag_out=` on a `Tabs` hears a tab dragged out of its strip, and
  `WindowOptions::held_at` opens a window under the pointer, which it then follows; let go
  over another window, that window's pages hear `window_dropped_here`.
- **Fixed: "Build error" stayed in the title bar over a page file with no mistake**, with
  Storvald built from its own sources, after a change to gogo and to one of Storvald's pages
  at once. Such a file now counts as a change to build.
- **Claude starts the name of a yes-or-no value with a verb** (`is_open`, `can_drag_pane_to_new_window`),
  in every project; one common word such as `editable` may stand alone. A rule Storvald
  carries: `bool-names.md`.
- **Claude offers a todo tracker before a bigger task**, and you choose. A rule Storvald
  carries for every project: `todo-trackers.md`.
- **Settings opens in a window of its own**, over Storvald's window: change a setting and
  watch it take effect in the tab you work in. The window keeps its place between starts.
  Esc or its close button closes it. On Windows it stays over Storvald's window and draws
  its own title bar; on macOS and Linux another window can cover it.
- **A TurboDot program can open more windows.** `host.nav.show_window(name, options, make)`
  opens a window with a page of its own, or brings the open one to the front. Its pages are
  in the same program: the same `host.app`, and `host.with_page` reaches them. A page's calls
  mean its own window: `host.nav.go`, `host.nav.back`, `host.platform.close_window()`.
- **A page draws its window's title bar with no code.** gogo's new `TitleBar` is the row
  that moves the window, and a `WindowButton` in it minimizes, maximizes or closes the
  window: `action=close`. `when maximized` in a button's block shows its other sign.
  `show_under_system_title_bar_macos_linux=true` or `false` says whether the bar shows on macOS
  and Linux, where the system draws the title bar. Breaking for a TurboDot program that drew one:
  `Page::TITLE_BAR` and the struct `TitleBar` are removed.
- **gogo has the thirteen page transitions itself.** Write `page_transition=feather` on a
  page's `View`: no block, no `uses`, no file to copy. The names: `turnstile`, `feather`,
  `continuum`, `ripple`, `swivel`, `tiles`, `zipper`, `domino`, `flap`, `burst`, `revolve`,
  `blinds`, `louvers`. A block of yours with the same name is used in gogo's place. In every
  one that moves items, the item that was pressed now leaves last, and no item waits longer
  than 0.48 s.
- **Code picks any of the thirteen while the program runs**, on any page:
  `host.ui.set_page_transition(OwnPageTransition::Tiles)`. The page's file writes nothing for
  it. Breaking for a host of its own: `Runtime::set_page_transition` takes `&mut Page`.
- **See and change one of gogo's page transitions in Storvald.** Hold Ctrl and click the name
  after `page_transition=`, or press F12 on it: the docs under the text show the block as
  gogo has it. "Copy into my project" under it writes the block to
  `page_transitions/<name>.gogo` beside your pages, adds the `uses` line and opens the copy.
  One of gogo's widgets, such as `ProgressBar`, shows its lines the same way.
- **Ctrl+click on any word of a `.gogo` file in Storvald.** A name of your project goes to the
  line that writes it, as before. Every other word, such as `Column` or `padding`, shows its
  docs under the text, and so does F12. A word with no docs says "Docs not found" and asks
  whether it is misspelled.
- **`outline_color=` with `outline_thickness=`**: a line inside a box's edge that takes no
  room. It is drawn over what is in the box, so `when hovered outline_color=…` is a ring under
  the mouse that moves nothing. The tour's lab tiles have one.
- **Breaking: `replay_page_transition` takes a direction**, and the page is told when it is off
  screen. `host.nav.replay_page_transition(PageDirection::Back)` plays the page's `back_exit`,
  then its `back_enter`. Between the two TurboDot calls `Page::out_for_replay`: change what the
  page shows there. The lab's photo page shows the next and the previous photo this way.
- **Changed: a shared item's flight (`each page_shared_item { fly … }`).** The box that leaves
  stays solid for the first part of the way and is gone before the middle, and the one that
  comes is solid from there: one thing that turns into the other, where two see-through copies
  flew. Two boxes of close shapes (not text) are stretched onto each other, each side by itself.
- **`easing=spring`**: a landing with weight. It goes past its end, a little back under it, and
  rests inside the step. `bounce=` says how far past, from 0.05 to 0.95 (0.45 when not written).
- **Changed, in a `page_transition`:** where a step's `offset=` is a calculation, the starts now
  count from the earliest item's, so `offset=0.3 * $item.x` is a wave that starts at once. In the
  two back slots, "where the person pressed" is the press that opened the page that leaves, not
  a press on a back button. With `pressed_item=last`, `back_exit` holds back the item whose box
  is about to fly.
- **Of several boxes with one `page_shared_as=` label, the first on screen flies** when no
  press, no earlier flight and no code says which. Before, nothing flew. A tile that opens a
  list now flies to the list's first row.
- **A page plays its transition again where it stands.** `host.nav.replay_page_transition(…)`
  has the page that asks leave by its exit and come in by its enter, with no
  page opened or closed; `replay_page_transition_inside(box)` does it for the page on top in a
  box. The tour's lab uses it: a press on an effect plays it at once, "replay" works on every
  page, and Shift held while you click plays the move at a fifth of the speed.
- **Fixed: a `press_tilt=true` box stood flat on a page that came in by a `page_transition`.**
  A tile of such a page now leans under the finger.
- **Breaking: `font_weight=` replaces `bold=`, and a font has a family.** Write
  `font_weight=bold` where a file said `bold=true`; an old `bold=` is an error that says so. The
  weights are `thin`, `extra_light`, `light`, `regular`, `medium`, `semibold`, `bold`,
  `extra_bold`, `black`, or a whole number from 1 to 1000. A family of font files is the value
  of a name, a row for each file: `$body = font_family { light = "res://fonts/Light.ttf" … }`,
  rows named by weight, by `<weight>_italic` or `italic`. A box with `font=$body` is drawn in
  the file of its `font_weight=` and `italic=`, the nearest the family has. In code
  `prop::BOLD` is `prop::FONT_WEIGHT`, which holds a `FontWeight`; `PropKey::Bold` is
  `PropKey::FontWeight`, a number. A `**bold**` word of a Label's text is in the family's bold
  file, an `*italic*` one in its italic file. Not yet: a weight other than bold on one variable
  font file, and a bold word of a Document in the family's bold file (it is drawn thicker).
- **`order=` on an `each` line of a `page_transition`, and `order=reversed(…)`.** A slot's
  `each page_item` or `each page_strip` line takes its own `order=`, over the block's.
  `order=reversed(diagonal)` is any order from its other end, and `right_left` is new beside
  `left_right`. So a block can play Back from the other side, as the tour's `blinds`, `louvers`
  and `tiles` now do. `PageTransition::order` is an `ItemsOrder` (an order, and whether it is
  reversed); `PageSlotPlan` has an `order`.
- **Breaking: `expo` is sharper.** `easing=expo_in`, `expo_out` and `expo_in_out` with no
  `exponent=` now use 7, the curve CSS easing lists and Godot call expo: `expo_out` is half way
  after a tenth of its time (it was a fifth of the way). It was 2, WPF's value, a curve gentler
  than `cubic`. Write `exponent=2` beside `easing=` to keep a movement as it was.
- **Breaking: the code of a `Surface draw=gpu` asks for its pass.** `Page::draw_surface_gpu`
  gets a `SurfaceTarget` where it got the pass: write `target.pass()` where you wrote `pass`,
  and only once there is something to draw. For a Surface that is turned, faded or darkened,
  gogo makes the Surface's texture and its pass at that call, so a page that returns without it
  costs nothing in such a frame. `UiRenderer::render_surface_pictures` takes the device too.
- **Breaking: a `Surface draw=gpu` turns, fades and darkens with its page.** `rotate=`, a
  `page_transition` that turns its page, `opacity=` and `brightness=` now reach what your code
  draws there: in such a frame gogo has the code draw into a texture and shows that. The build
  no longer refuses `rotate=` on such a Surface (G7017 is retired), and a debug build no longer
  stops when one turns. `SurfacePlace::opacity` is gone: gogo fades the drawing. A program with
  its own frame loop calls `UiRenderer::render_surface_pictures` before its pass; a TurboDot
  program changes nothing. `Draw::GpuSurface` has a `brightness`.
- **A page in a box turns with the box.** A `ChildPage` in an item that a `page_transition` or
  an anim turns was drawn upright. `PagePose` has a `turn` (breaking for code that writes one
  out: add `..PagePose::IN_PLACE`). A page shown as strips (`each page_strip`) has the pages in
  its boxes and its `draw=gpu` Surfaces in the picture.
- **`pressed_item=last` on a `page_transition`.** The item the person pressed leaves after
  every other one, as a pressed tile of Windows Phone does. `ripple` and `continuum` in
  `examples/tour/ui/turnstile.gogo` say it.
- **`press_tilt=true`: a pressed box leans away under the finger.** About its middle, while it
  is held, and it lies back when the finger lifts. `tap_pulse=true` is still the swing after a
  tap.
- **`letter_spacing=` on a Label.** Room after each letter, in epx; under zero the letters stand
  nearer.
- **`stagger_max_total=` and a tool's stagger hold for a calculated `offset=`.** A wave written
  as `offset=0.0006 * $item.distance_from_tap` took as long as the window is wide. The cap now
  limits how much later than the earliest item the last one starts.
- **`field_of_view=` is measured on the page's longer side.** A wide page that swings on its
  left edge came past the camera. A page higher than wide looks as before.
- **A tile shown as a picture keeps its half clear pixels.** `UiRenderer::set_external_tile`
  shows a tile `render_to_texture` drew; the strips of a page with no background had darker
  edges on its letters.
- **Breaking: a color's alpha is `alpha(black, 0.5)`.** `black/0.5` no longer builds: `/` divides.
  The build's line names the call to write. A gradient stop's place goes after it:
  `alpha(black, 0.5)@1`.
- **A step of an anim takes a calculation.** `to=40 + 150 * 2` in a step's `from=`, `to=` and
  `offset=`: numbers with `+`, `-`, `*`, `/` and parentheses. `each page_item as $item { … }` names
  the item a step moves, and the calculation reads its numbers: `$item.index`, `$item.count`,
  `$item.direction_from_tap.x` and `.y` (away from where the person pressed),
  `$item.distance_from_tap`, `$item.x`, `$item.y`, `$item.random`. So each item of a page can move
  its own way: `translate.x to=150 * $item.direction_from_tap.x` blows them away from the press,
  and `offset=0.0006 * $item.distance_from_tap` starts them as a wave, as `ripple` does. An `each` of an `anim`
  takes `as` too, and knows `index` and `count`.
- **`translate.z` and `pivot_depth=`: depth for the boxes an anim moves.** `translate.z to=200` in
  an anim brings a box toward you: nearer is larger. `pivot_depth=0.5` on a `page_transition`
  line puts the point its items turn about behind the page, so `pivot_page=0.5x0.5,
  pivot_depth=0.5` turns two pages as faces of one cube. `back_side=hidden` beside it draws no
  face that the camera sees from behind.
- **`each page_strip` moves strips of a picture of the page.** `each page_strip columns=8 { … }`
  in a slot of a `page_transition`, in the place of `each page_item`: the page is shown as a
  picture of itself, cut into eight strips side by side (`rows=6`: one under another), and the
  steps move each strip. `blinds` and `louvers` in `examples/tour/ui/turnstile.gogo` are written
  with it.
- **`brightness=` darkens a box and all in it.** 0 is black, 1 as written; the box stays solid.
  It is a property, a `when` state and a step of an anim, as `opacity=` is.
- **A page says how it comes and goes in a `page_transition` block.** The block has four slots:
  `forward_enter`, `forward_exit`, `back_exit`, `back_enter`. The page's `View` names it:
  `page_transition=slide`. `each page_item { }` in a slot moves each box marked `page_item=true`
  by itself, one after another (`order=`, `stagger_by=`, `stagger_max_total=`).
  `wait_for_completion=true` on an exit holds the other page back until the exit ends.
  `rotate.y` and `rotate.x` turn a box in 3D, in a slot and in any anim, and `pivot_page=0x0.5`
  hinges a page's items on its left edge, as a Windows Phone page turns. `pivot_item=0.5x1` hinges
  each item on its own bottom edge, and `every_other_item=mirrored` plays the mirror image, left to
  right, for every second item. `field_of_view=90` is how wide the camera sees the boxes that
  turn: a wide one turns deep. Thirteen such transitions are written out in
  `examples/tour/ui/turnstile.gogo` to copy: `turnstile`, `feather`, `continuum`, `ripple`, `swivel`,
  `tiles`, `zipper`, `domino`, `flap`, `burst`, `revolve`, `blinds`, `louvers`. The tour's "Transitions" page is a lab for them: a bar picks
  the effect, and the pages of a small phone (tiles, people, messages, photos, settings, a long
  list) open by it in a box beside the bar. Three sliders play every effect faster or slower,
  with its items further apart, and with the camera nearer or further, and "replay" plays the last
  open again. The lab looks as a Windows Phone did: thin titles, flat tiles 150 a side, and the
  effects turn on that phone's curves (`bezier(0.7, 0, 0.84, 0)` out, `bezier(0.16, 1, 0.3, 1)` in). A page opened in a box (`open_pages_inside=true`)
  plays the whole transition, as one that covers the window does, and `clip_contents=true` on
  the `ChildPage` line cuts its pages at the box's sides while they turn. In Storvald's
  editor Ctrl+click on `slide` of `page_transition=slide` goes to the block, and the blocks' names
  are offered after `page_transition=`.
  **Breaking:** `on:uncover` is gone, and a root's `on:show` and `on:hide` no longer play when
  TurboDot opens and closes its page; `swing` in an anim is `rotate.y` now, with `pivot=0x0.5`
  on the box. Move them into the slots: the cookbook's "How do I slide
  a page in and out?" has the new `sliding_page.gogo`. `Runtime::play_hook` and `Hook` are gone
  with them; `Runtime::is_hook_playing(page, node, Hook::Show)` is
  `Runtime::is_on_show_playing(page, node)` now, and `is_on_hide_playing` for `on:hide`.
- **A box flies from one page to the next.** `page_shared_as=person_photo` on a box of each page,
  and `each page_shared_item { fly duration=0.5 }` in an enter slot of the page that comes: the
  pressed row's photo grows into the next page's photo, and flies back at Back. A `Label` flies by
  the box of its text and an `Image` by the box of its picture, so a name in a row lands exactly
  on a title that fills its page's width, and so does a `Button` with `text=` and no body.
  `continuum` in `examples/tour/ui/turnstile.gogo` shows
  it. The cookbook's "How do I make the pressed item fly to the next page?" has the lines.
  A program in which one page alone carries a label does not build.
- **A person can turn motion off.** `host.nav.set_motion_settings(…)` takes two settings, one for
  page transitions and one for every other anim, each `On`, `Off` or `OsPreferred` (plays unless
  the person asked Windows or Android for less motion). With page transitions off nothing moves:
  a slot plays its `opacity` lines alone, all items at once, and a transition that writes none
  has its page there at once. With the other anims off an anim shows its end at once. Both start
  as `On`. `MotionSetting::AtSpeed(0.5)` plays that kind of motion at half the speed its file
  writes. The cookbook's "How do I let a person turn motion off?" has the lines.
- **Code picks the block a page plays.**
  `host.ui.set_page_transition(ui::turnstile::PageTransition::Tiles)`: the build writes
  `enum PageTransition` once for a file of blocks, in a module named as the file, so the same
  variant names the block on every page that uses the file.
  `host.nav.set_page_transition_tuning(…)` is for a tool's sliders: it stretches every block's
  stagger and sets every block's `field_of_view=`.
- **An SVG that moves plays in your app.** `anim think for=spark` plays the CSS
  animation in the SVG of the `Image` named `spark`: `@keyframes` that move
  `transform`, `opacity` and `stroke-dashoffset`. `repeat=forever` and `speed=` go on the anim's line.
  SVG's own `<animateTransform>`, `<animate>`, `<set>` and `<animateMotion>` play too.
  Colors change as well: `fill`, `stroke`, `color` and their opacities, mixed in Oklab.
  So do a shape's numbers: `d`, `r`, `cx`, `width`, `stroke-width`, `stroke-dasharray` and the like.
  Animation elements may start each other (`begin="a.end"`), and a picture whose animations wait for a click
  is started by your page. An icon in `currentColor` can go to a written color and back.
- **Your page moves the parts of an SVG.** Each element with an `id` is a part:
  `part.core.opacity=0.5` on the `Image`, `spark.part.rays.rotate` in an anim.
  The words are `opacity`, `rotate`, `scale`, `scale.x`, `scale.y`, `translate.x` and `translate.y`.
  An `id` such as `left-eye` goes in quotes: `part."left-eye".opacity=0.5`.
  The build warns of an `id` the file does not have.
- **An SVG's `aria-label`** is what a screen reader says for the `Image` that shows it,
  unless the `Image` has an `accessibility_name=` of its own.
- **Storvald plays an SVG that moves** in the tab that opens its file, with Pause and a slider for the time.
- **`easing=bezier(0.42, 0, 1, 1)`** is a curve of your own on an anim or one of its lines:
  the four numbers CSS writes in `cubic-bezier(…)`.
- **`color=` on an `Image`** is the color of the `currentColor` shapes of its SVG:
  one icon file shows in any color.
- **`cargo turbodot assets motion <file>`** prints what moves in an SVG: how long it
  plays, and each element that moves with its animations.
- **A chat begun anew with `/clear` shows once in "Working on"**, and goes on with its new
  conversation when its program starts again. It showed twice, and went on with the conversation
  from before `/clear`.
- **An app that runs live in Storvald keeps moving while the mouse is still.** In a project that
  Storvald opened at its start, an animation of the app stopped half way until the mouse moved.
- **A program's state can keep the window's waker from its first line**:
  `Program::new_with_waker(&ui::BUILT, |waker| AppState { waker }, FirstPage)`. A thread that the
  first page starts wakes the window with it. Breaking: `Waker::default()` is removed, as a waker
  made apart from its program wakes no window, and `Waker::new` is now `Waker::for_test`.
- **Pages follow their files by a call on the program**: `program.follow_page_files()` after
  `Program::new`. `Program::following_page_files` still builds, with a warning that says what to
  write. Breaking: `Program::following_page_files_in` is removed, write
  `program.follow_page_files_in(folder)`; a page's `host.files.follow_page_files(folder)` is now
  `follow_page_files_in`.
- **Live run says which of the two to update when an app and Storvald use different TurboDot
  versions**: the app's `turbodot` dependency when the app's is older, Storvald when the app's is
  newer. Breaking: `Guest::is_of_another_version` is now `Guest::another_version`, which says
  older or newer.
- **Opening a project no longer changes its `.gitignore`.** Storvald adds the line for
  `.claude/settings.local.json` when you answer "Yes" to "Keep Claude's memory for this project
  inside the project?", and at once in a project it makes. Before, `git status` showed the change
  before you had answered.
- **Fixed: Pick in Live run works in every app.** It outlines the box under the mouse, and a
  click opens that box's line. Before, in an app that never calls `program.follow_page_files()`,
  Pick outlined no box and a click opened nothing. In an app with a layer over its pages, such
  as the tour, Pick outlined the whole window and a click opened the layer's file. What you
  type in a page's file now shows at once in every app too.
- **The tour's messages tile flies to the title "messages"** of the page it opens when the
  effect is `continuum`. It flew to the first row and turned into "Anna".
- **"Debug keys" in Live run**, on at first. While it is on, hold Ctrl and click a box of your
  running app to open its line, also while the app has the keyboard: before, the app got Ctrl
  then. Turn "Debug keys" off and the app gets Ctrl. Ctrl+P goes to a file either way, and
  opens the file beside the app. A line under the tools says which keys are on.
- **"Preview" over a `.gogo` file**, beside "Copy" and "Wrap": press it to hide the page beside
  the text, for that file. "Go to definition", the colors and the list of words keep working
  while the page is hidden, and F1 shows the page again with its docs. Each open file comes
  back at the next start as you left it.
- **Settings has "Gogo UI preview"**: whether a `.gogo` file opens with its preview. "On for
  file open, off for Run live pick" at first, so a box you pick in your running app opens its
  line with the text alone. "On" and "Off" are the other two.
- **A `.gogo` file's preview says "Ctrl+click pick"** on a line under its tools: hold Ctrl and
  click a box of the page to go to the line that wrote it. Ctrl did that before, and nothing
  said so.
- **Ctrl outlines the box under the mouse at once in Live run.** The outline came a fifth of
  a second late whenever the mouse lay still over your app. Storvald now waits only right
  after you typed with the mouse lying there, so that Ctrl+S outlines nothing.
- **"Own window" in Live run is a switch**, there before your app runs too: turn it on, press
  "Run", and your app opens in a window of its own. Turn it off to bring the app into the
  pane. It read "Bring back" while the app was out, and was greyed out with no app running.
- **A page with a `page_transition` stays still in its preview while "Entrances" is off.** It
  turned in again at each letter you typed in its file.
- **Live run says which saves show in your app where the switch does not**, on the line under
  its tools: "Hot reloading for Gogo UI only" when hot reload is off and your app's pages
  still follow their `.gogo` files, and "Own window: Hot reloading for Gogo UI and code" (or
  "for Gogo UI only") while your app is in a window of its own.
- **Live run says why Ctrl+click picks nothing while hot reload is off**: "Turn hot reload on
  to pick with Ctrl+click", at the right of the line under its tools. "Debug keys" is not lit
  then. Ctrl+P goes on working.
- **The list behind "…" in Live run's tools has a background.** What was under the list showed
  between its tools, and through a greyed-out one.
- **gogo: the list behind a Toolbar's "…" looks like its Toolbar however the Toolbar got its
  look.** A `background=` from a style, a `when` or code now reaches the list; before, only
  the words on the Toolbar's own line did.
- **Storvald comes back in front after an update on Windows.** It restarted behind the window
  of another program.
- **Live run says why a save does not show yet**, on the line under its tools:
  "Reading your app's source. Changes will show in a moment" right after a start. The words
  lay over your app's lower edge before, and gave no reason.
- **A message you are writing to Claude is there after an update or a restart.** Storvald
  keeps the words of the box a second after your last letter, and puts them back when the chat
  opens. Pictures of a message you did not send are not kept.
- **Storvald takes far less of your graphics card while something small moves**: it repaints only
  the parts of a window that changed. Two rings that turn on a 4K screen take a ninth of what they
  took. When most of the window changes, a frame takes about a third of the time it took. The same
  holds for every app made with gogo, on phones too: where one number changes on a page of text, an
  old OnePlus takes a third less time for a frame.
- **Breaking: a gogo style starts from another as a box does.** Write
  `style Warn .ToolButton, background=#AA0000` in place of `extends=ToolButton`, and name two to
  start from both: the later one counts more. The same on a `text_theme` line.
- **Breaking, for an app whose code draws in a `Surface`: the code says when its drawing changed.**
  gogo repaints only the parts of a window that changed, and cannot see what your code draws. A
  page with a `Surface draw=gpu` implements `ui::<file>::SurfaceChanges`, one function for each
  Surface, and does not build without it: the compiler names what is missing.
  `set_picture_texture` takes `Pixels::Changed` or `Pixels::Same` at its end. Draw into the texture
  again, hand it over again. A host with its own renderer says the same to
  `UiRenderer::set_external_image`.

## 0.7.3

- **Run live** shows each save in a `compiled` crate at once too, instead of having
  cargo build the crate again each time. Your first save there restarts your app once:
  in Storvald itself after 14 s, and the next saves show after 0.3 s.
- **Run live** takes your saves sooner after a start of a large app.
- **Run live** shows a new handler, a new `Label`, a new type and a field in a
  `Serialize` type in under a second in a large app too, and an edit of your tests
  makes no code again. In Storvald itself each of these took 3 s or more before.
- **Run live** says so when a macro outside of functions is not there, as with
  `#[derive(Serialize)]` before its `use`, or has no rule for what you give it. The
  text of a `compile_error!` there is told too.
- **Run live** reads more code as rustc does: the macros of `winapi`, `#[cfg]` at a
  macro call in a block, a type of your own that has the name of one from
  `use library::*`, `derive`s of older crates, `*include_bytes!(…)`, an iterator with
  25 `.chain(…)`, and types as deep in each other as those of `wgpu`.
- **Run live** gives `include_str!` its text where a macro puts the file's name
  together, as in `include_str!(concat!("pages/", $name, ".txt"))`, and shows each save
  of that file.
- **Run live** no longer mixes up statics of two types whose `impl`s name `T::Key`, or
  of closures in generic functions.
- **Run live** starts sooner the second time in apps with `#[ctor]` or
  `inventory::submit!` in several modules.
- **Run live** says what is wrong with `x = (y, y); y = (x, x);`, and with a macro that
  calls itself twice. Before, Rinko used up your PC's memory.
- **Run live** tells a mistake sooner. In Storvald itself: a wrong type after 0.2 s, a
  renamed function that many files use after 0.3 s, not 1.5. The first mistake after a
  start shows after 0.4 s, not 5.6, once the app has run for 20 s.
- **Run live** takes a third less time for a field with another type, and for a
  function with one parameter more.
- **Claude can ask your running app** without a wait. `status` took 2 seconds more for
  each earlier run that had crashed or was ended with your PC.
- **Tests** no longer tells of "type annotations needed" in right code after you took
  away the last `use` of a dev-dependency.
- **Styles in gogo:** a `Radio`, `Check` or `Button` with a `when selected` in its style
  no longer switches off the `when selected` of the widget in it. Both show, and where
  both set one property, the style of the `Radio` wins.

## 0.7.2

- **Tests** in the **Run live** tab also runs the tests of your workspace's
  crates that the app uses. After a save, what failed last time comes first, then
  the tests in the file you saved, then the short ones.
- **Run live** runs more Rust as rustc does. `rand` 0.8 gives right decimal numbers,
  a value with `#[cfg]` in a `vec![]` is there or left out, `stringify!` gives the
  same text, an `impl` in a function counts for `&mut` of its type too, and a
  closure can use a variant of a type alias. A negative number from a macro, as in
  `offset!(-1)` of `time`, is no longer 0, and a function can be an `AsyncFn`.
- **Run live** runs what is new in Rust 1.101: an `extern "C" fn` can stand where a
  closure can, and `let b = -a;` before the type of `a` is known.
- **Selected words** show in a field with a light background too, in the words' own
  color. And a field whose words your code or a key selects no longer has the round
  handles for a finger, as the find bar had. New for your code:
  `host.ui.select_all()`.
- **Claude can use your running app** while your PC is busy: a slow answer no longer
  makes "Nothing runs live here" out of a running app.
- **Tests** no longer tells of "type annotations needed" in right code because of a
  dev-dependency that your tests don't use, such as `criterion`.
- **Run live** on Linux and macOS: numbers of 128 bits to and from decimal ones are
  right, and `rand`'s `thread_rng()` starts.
- **Run live**: code of a crate that Rinko reads wrong no longer runs with a wrong
  value. It stops, and the pane names the function.
- **Run live** runs what registers itself before `main`, as `inventory`, `ctor` and
  `typetag` do. Before, such lists were empty. With `linkme`, the pane says that Rinko
  can't run it.
- **Run live** says what is wrong with a function that calls itself with a larger type
  each time, as in `grow(Some(value))`. Before, Rinko used up your PC's memory. The
  pane also names a macro that has no rule for what you give it.

## 0.7.1

- **New App**: say what it is and what matters most, pick what it is made with
  (TurboDot, HTML, Svelte, Godot or another), and press
  **Create**. Claude makes the first version from a template and asks only what
  you left open. A TurboDot project runs from the first minute and can update
  itself: **Settings**, **Signing keys** keeps the folder of the keys that takes.
- **Run** beside a project's name starts it in a terminal, which stays open when
  the program ends. The command is one line of `.storvald/run.txt`: write it, or
  have Claude do it.
- **Run live**, under **Working on** in a Rust project, opens a tab: press
  **Run**, and your program runs and changes while it runs. Save a file, and it
  goes on with the new code and the values it had. A `.gogo` page changes as you
  type. A TurboDot app runs in a pane, one that starts with `turbodot::Loop` too,
  and any other program beside Storvald. A
  mistake's file opens beside your app, and the pane says why the app had to
  start again. It has three seconds to save first. Change code that your app is
  past, or still in, such as a thread's own loop, and **Run again to see your
  change** says so. Add a case to an enum,
  and your app runs on while the pane names the lines that still need code for
  that case. Go to another branch,
  or add a page or a crate to `Cargo.toml`, and it stays open until that is
  built. New pictures and changed ones show too. The middle of the pane
  says how far a start is, and why the app stopped; the line under **Working
  on** says it in a word or two. Press **Stop**, then **Run**, and your app
  starts as soon as it has saved. A new app made with TurboDot runs live
  from the start, beside Claude's chat. After you open Storvald again the tab is
  there, with **Run** in it. What your app needs is built from the moment you
  open the project. Your Rust project can lie one folder down from the folder you
  open, and where a project has several programs, the pane asks which one to run
  and keeps your pick. **Tests**
  in the pane runs the project's tests too, and after each save those that
  reach what changed.
- **Hot reload**, a switch in the **Run live** tab: off, your app is built and
  run as `cargo run` does it, for code that Rinko can't run and for an app made
  with an older TurboDot. After a save, **Run again to see your changes** stands
  over the app. Where hot reload stops an app from starting, the tab says why,
  and **Run without hot reload** is under it. Hot reload needs Rust 1.100 or
  newer.
- **Pick** in the **Run live** tab: click a box of your running app, and its
  line in the `.gogo` file opens beside the app. Or hold Ctrl and click, unless
  you clicked in the app last: then Ctrl is the app's own key. The other way too:
  put the caret on a line of a `.gogo` file, and its boxes are outlined in your
  running app.
- **Claude can use your running app**: it reads the open page, presses, types
  and takes a picture, without a build.
- **Copy** beside a project's folder puts its path on the clipboard.
- **+ New session** starts at once, and Claude names it.
- **In a chat**, paste a picture into your message or drop picture files on it;
  press one to see it large. What you say while Claude works is **Queued**, and
  **Remove** takes it back. The bar under the message says which Claude
  answers, how full its memory of the chat is and how many agents work in the
  background. Press the model to pick another one or how hard it thinks,
  **Context** to compact the conversation, **Agents** to see what each does and
  to stop one. It turns **Remote Control** on too, and that stays on: your phone
  reaches the chat with its tab closed, and again after Storvald was closed and
  opened.
- **A screen reader** (Narrator, NVDA, VoiceOver) reads Storvald's pages,
  your files and Claude's replies, and presses what is on them. It says each
  reply and each question of Claude's as it comes. Tab goes to the links in a
  text too, and Enter opens one; the arrows and Page Down scroll it.
- **Claude sees your `.gogo` pages**: ask it to look at one, and it draws the
  page and reads the picture. Ask it to check them, and it lists each mistake.
  It does neither by itself.
- **Files**: the caret's line is marked, and a right click has Cut, Copy, Paste
  and **Go to definition**, which goes from a handler to its Rust code.
  Alt+Left goes back to where you were. F3 finds the next place.
- **Long lines** of a file go on past the edge, and you scroll sideways. Press
  **Wrap** over the file, or Alt+Z, to fold them in every file. Storvald keeps
  what you pick.
- **Select a column**: hold Alt and drag down over the lines. In one line it
  adds a word to what is selected.
- **Docs under a `.gogo` page**: what the word at the caret does, with an
  example to copy, or the lines that write a name of yours. **Home** has every
  word, whole pages to copy and answers to "How do I…?". **Back** goes to
  where you were, **Pin** keeps a page while you type, and Ctrl+F after a
  click in them finds in the page and lists the others that have the words.
  Press **F1** or **Docs** to turn them on and off.
- **gogo** has a progress bar, an On/Off switch and a find bar of its own:
  write `ProgressBar`, `OnOffSwitch` or `FindBar`, with no `uses`. A file of
  menus shows them open in its preview.
- **TurboDot programs inside yours**: a box of a page runs any TurboDot program,
  as a process of its own (`GuestBox`, "How do I show another program inside
  mine?" in the docs).
- **In a TurboDot app**, Tab reaches the first button of a page before anything
  was pressed.
- **Zoom**: hold Ctrl and turn the wheel over text, a Markdown file, the
  project tree, tabs, a preview, a terminal or a chat, and each of its kind
  zooms. Ctrl+0 brings its size back. **Settings**, **Zoom** has a level for
  each, and how far a notch of the wheel goes. A preview zooms as a picture:
  move it with the middle mouse button.
- **A row of file tabs** has its scroll bar at the top.
- **After a crash** Storvald says so at its next start. **Show why** opens what
  went wrong, to read or copy. A power cut leaves your settings and open tabs
  whole.
- **Messages** name the file or the setting, then the reason: "Cannot save file
  `notes.md`. The disk is full."
- **Known fault**: an app that uses `rand` 0.8 gets wrong random numbers under
  **Run live**. `cargo run` gives the right ones, and so does **Hot reload** off.
  The next version fixes it.

## 0.6.0

- **Updates in place**: Storvald finds new versions and downloads them while
  you work. **What changed** says what is new. Press **Update** to restart
  into the new one: terminals and Claude sessions keep running.
  **Settings**, **Go back to the version before** undoes it.
- **Pick where updates come from** in **Settings**, **Updates**: each
  release, each build before it is released, your own build, or none.
- **Rules and skills** update while Storvald runs. A row in **Skills &
  rules** says what changed, and **Take the version before** undoes it.
- **Storvald builds itself**: pick **Local build** in **Settings**, open its
  sources as a project, and each change builds in the background once Claude is
  done. Turn **Auto-build** off in the title bar to build only when you press
  **Build**.
- **Claude Code** in a chat or a terminal: sessions by project under
  **Working on**, Claude's questions as buttons.
- **Terminals** beside your files. They come back at the next start, also after a
  crash. Open Storvald within a minute of one, and what ran in them still runs.
- **Files**: the keys you know from VS Code, colors for 24 languages, many
  carets. Files save by themselves, and typing not saved yet survives a
  restart.
- **Storvald's own pages** change at each save while its sources are open,
  boxes added or removed too.
- **`.gogo` pages** beside their text, changing as you type. Click a box to
  go to its line, try the page on a phone, a tablet or a window.
- **A program Storvald needs and can't find** (Git, Claude Code, Rust): it says
  so where you need it, with a button to get it.
- **Go anywhere**: Ctrl+P opens a file, Ctrl+F finds in it, Ctrl+click goes
  to where a name is written.
- **Your layout**: drag tabs and panes where you want them. Storvald opens
  as you left it.
- **Settings** opens in its tab, with the other tabs and the window's buttons
  in reach. Press the tab again to leave it.
