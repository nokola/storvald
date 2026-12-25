---

date: 2026-12-25

---

# How does live app embedding work in Storvald?

Typically, IDEs embed running process' window in their view, which comes with potential issues:

The main problem is on Windows: the system treats two programs as one, and neither was made for that. It is allowed, but Microsoft's Raymond Chen calls the consequences [very hard to manage](https://devblogs.microsoft.com/oldnewthing/20130412-00/?p=4683), and near impossible when one of the two doesn't know about it.

1. **A hang hangs both apps.** Windows ties the keyboard and mouse input of both programs together. If the app gets stuck in a loop, the editor can freeze too. Chen says that re-parenting a window [synchronizes the two threads](https://devblogs.microsoft.com/oldnewthing/20130607-00/?p=4143).
2. **The embedded window always lies on top.** The editor can't draw over it. A menu that opens above the app disappears behind it, and rounded corners, fades and overlays don't work there.
3. **Resizing looks rough.** Two programs change size at their own pace, so you see black edges or a stretched picture while you drag.
4. **The keyboard gets confused.** Once you click into the app, the editor's shortcuts stop working, and its title bar can look inactive. Tab doesn't lead back out either.
5. **It shows for a moment.** The app opens its own window first, with a title bar and a taskbar button, and only then moves into the editor.
6. **Different screen scaling.** If one program knows about 150% scaling and the other doesn't, Windows [refuses or changes one of them](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setparent), and the app comes out blurry or in the wrong size.
7. **It's different on every system.** Windows and Linux with X11 allow it, macOS doesn't, and Linux with Wayland has no direct way.

**A good example is Godot.** Its editor runs the game as a separate program, so a crash doesn't take the editor along, and since 4.4 it places the game's real window inside the editor. 

That [came to Windows and Linux first](https://godotengine.org/releases/4.4/index.html), because macOS doesn't allow it. For macOS, Godot 4.5 [sends the picture from the game to the editor](https://godotengine.org/article/dev-snapshot-godot-4-5-dev-4/) instead. 

Storvald uses that second idea on every system.

In Storvald, no window is embedded. The user's app (aka "your app") draws pictures without opening a window of its own, and Storvald shows those pictures in the pane.

To do that, Storvald is build on TurboDot - a custom host 2D engine, part of the Storvald repo. The engine interops with Storvald and Gogo UI. This is the recommended way to build Storvald-powered apps, although other ways also work.

![image.png](image.png)

**How embedding works, frame by frame**

1. Storvald starts your app as a separate program and tells it "you're running inside another one". So the app opens no window.
2. Your app draws each frame as usual, but into a texture on the graphics card that both programs have open.
3. The app says "picture ready", and Storvald draws that texture into the pane, like any other picture on its page. The pixels never leave the graphics card, so this costs almost nothing.
4. Your mouse, your keys and the pane's size go the other way, as short messages over a local connection.
5. The app draws its next frame only after Storvald has shown the last one. So the two stay in step, and an app where nothing moves draws nothing.

This shared texture works on Windows with Direct3D 12. Everywhere else the picture goes through memory that both programs can read, and only the rows that changed are copied. The app's first pictures take that way too, because starting the graphics card takes half a second.

**Why not embed a real window?**

- **If your app crashes or hangs**, Storvald is unaffected and shows the last picture.
- **Any size works.** **Phone** and **Tablet** simply tell the app another size, with no real window to squeeze.
- **It behaves like a part of the page.** Menus can open over it, and it moves and clips with the pane, unlike embedded windows that's always on top.
- **AI can look at it too,** by asking for a picture. → this is **HUGE for saving tokens and quick AI progress. Storvald is made with AI in mind, after all.**

This is for TurboDot apps, and they need no change for it. Any other Rust program runs beside Storvald, and the pane shows its text output. **Own window** in the toolbar gives a TurboDot app a real window when you want one.
