# cargo-turbodot

Builds a TurboDot app for Android. You write a few facts about the app in its `Cargo.toml`: its launcher activity's name, its icon, its ids. The tool writes the Android project from them, builds the Rust with cargo-ndk, then runs Gradle. The app's repository holds no Android project and no Java.

It also draws the app's icons from one picture and one color: Android's at every build, a Windows program's `.ico` and a homepage's pictures with `cargo turbodot icons` (see [The app's icon](#the-apps-icon)). For a program on a PC it makes the release that the program updates itself from.

## Install it at your TurboDot's version

```text
cargo install cargo-turbodot --version 0.7.0
cargo install cargo-ndk
```

Install the version of TurboDot your app builds. The tool refuses any other: the project it writes must fit the Java and Rust of that TurboDot. It also needs `ANDROID_HOME` (the Android SDK), `ANDROID_NDK_HOME` (an NDK) and a JDK for Gradle.

## Build a first APK

Put the facts in the `Cargo.toml` of the crate that builds the app's native library (the `cdylib`):

```toml
[lib]
crate-type = ["cdylib"]

[package.metadata.turbodot.icon]
picture = "icon/notes.svg"
background = "#1E2A44"

[package.metadata.turbodot.android]
activity = "com.example.notes.MainActivity"

[package.metadata.turbodot.android.variants.dev]
id = "com.example.notes.dev"
name = "Notes dev"
signing = "debug"
```

Android starts the app by calling the library's `android_main`, which hands the app's program to TurboDot:

```rust
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: turbodot::android::AndroidApp) {
    let options = turbodot::StartOptions { title: "Notes".to_string(), ..turbodot::StartOptions::default() };
    turbodot::start_on_android(app, options, program().expect("the pages can be shown"));
}
```

`program()` makes the app's `turbodot::Program`, the same one a PC's `main` hands `turbodot::start`. Storvald's `examples/notes` is a whole app built this way (`cargo turbodot android apk --variant dev -p turbodot-example-notes`).

Then build:

```text
cargo turbodot android apk --variant dev
```

That makes `target/turbodot/notes/out/dev.apk`. The tool writes the `MainActivity` class itself.

Then put it on the connected phone and start it:

```text
cargo turbodot android install --variant dev
```

A fact the tool doesn't know stops it, so a misspelled fact never builds an app without it:

```text
cargo-turbodot: error: .../notes/Cargo.toml: [package.metadata.turbodot.android] has no fact `actvity`; its facts are: activity, category, orientation, ...
```

## The commands

- `cargo turbodot android apk --variant <name>...` builds an APK per variant: `out/<variant>.apk`.
- `cargo turbodot android bundle --variant <name>...` builds an app bundle per variant, for the store: `out/<variant>.aab`.
- `cargo turbodot android project` writes the Android project only, to look at.
- `cargo turbodot android install --variant <name>` installs the variant's APK on the connected device and starts it. It builds nothing: run `apk` first.
- `cargo turbodot icons` draws the app's icon into the files an app checks in: the Windows `.ico` beside the picture, and a homepage's pictures when the icon names a `web` folder. It takes `-p` and `--manifest-path`, and needs neither the Android SDK nor Android facts.
- `cargo turbodot release-key <file>` makes the key your releases are signed with, and prints its public half for your program.
- `cargo turbodot release --key <file> --build <n> --out <folder> <program>...` makes the folder a program on a PC updates itself from, to upload to any web server. See "How does my program update itself?" in TurboDot's docs.

The build commands' options:

- `-t <abi>`: `arm64-v8a` (the default), `armeabi-v7a`, `x86_64`, `x86`; repeat it for more.
- `-p <package>`: the app's crate, when the workspace has more than one with facts.
- `--version-code <n>` and `--version-name <text>`: the store's numbers. The code is `major*10000 + minor*100 + patch` of the crate's version unless given.
- `--test-ads`: Google's test ad units in place of the app's.
- Everything after `--` goes to `cargo build`, e.g. `-- --release --no-default-features`.

`install` takes `--variant` (one), `-p`, and:

- `--apk <file>`: the APK to install, when it is not the variant's `out/<variant>.apk` (a copy kept under another name). An APK that is not the variant's app is refused, so `--variant dev` can never install over another app of the phone.
- `--serial <id>`: the device, when more than one is connected (`adb devices` lists them).
- `--no-start`: install only.

It needs `ANDROID_HOME` alone: the SDK's `platform-tools` (adb) and one `build-tools` folder (aapt2).

## Every fact

In `[package.metadata.turbodot.android]`:

- `activity` (needed): the launcher activity's class with its package. Android ties the home-screen icon to this name, so keep it once the app ships.
- `category`: one of Android's app categories (`accessibility`, `audio`, `game`, `image`, `maps`, `news`, `productivity`, `social`, `video`). Android's settings group the app's storage and battery under it.
- `orientation`: Android's `screenOrientation`. The default, `fullUser`, turns with the phone only while the user's auto-rotate is on.
- `window_background`: the window's color before the first frame, `"#RRGGBB"` or `"#AARRGGBB"`. Black by default.
- `optional_features`: hardware the app can do without, so the store still offers it where that hardware is missing, e.g. `"android.hardware.touchscreen"`.
- `permissions`: the app's own permissions, e.g. `"android.permission.CAMERA"`.
- `share_in`: the file types other apps can share, open or edit in the app, e.g. `"image/png"`.
- `backup_files`: the files in the app's folder that Android's backup keeps, e.g. `"settings.json"`. With none, the app has no backup.

The table `icon`, for an app with Android pictures of its own: `legacy` (Android 7 and older), `background` and `foreground` (the adaptive icon), and `monochrome` if the app has one. Each is a PNG path from the crate's folder. They win over a drawn icon; an app with neither table is refused.

The table `ads`, needed exactly when the app turns TurboDot's feature `ads` on: `app_id`, `banner` and `full_screen`, the ids the ad service gave the app.

A table per variant under `variants`, e.g. `variants.dev`:

- `id` (needed): the application id, e.g. `"com.example.notes"`.
- `name` (needed): the name under the icon.
- `signing` (needed): `"debug"`, or a store key held in environment variables:
  `{ keystore_env = "NOTES_KEYSTORE", password_env = "NOTES_PASSWORD", alias_env = "NOTES_KEY_ALIAS" }`. The key's password is the keystore's unless `key_password_env` names another.
- `ads`: the variant's own ad ids, when they differ from the app's.

## The app's icon

In `[package.metadata.turbodot.icon]`:

- `picture` (needed): an SVG drawn on nothing, a path from the crate's folder, e.g. `"icon/notes.svg"`. Its box is its `viewBox`.
- `background` (needed): the color behind it, `"#RRGGBB"`.
- `web`: a folder, from the crate's folder, for a homepage's pictures.

Every icon is the picture on a plate of the color with rounded corners, the picture in the plate's middle 80 %:

- Android: each build draws the whole icon (Android 7), an adaptive icon's two layers (the color, and the picture inside the part every launcher shows) and a themed icon's one-color layer. Nothing to check in.
- Windows: `cargo turbodot icons` writes the `.ico` beside the picture (`icon/notes.ico`), sizes 16 to 256. Check it in, and run the command again after a change to the picture or the color. The app's build script puts it into the program with TurboDot's `turbodot::build::windows_program`, and the window shows it with no code: see "Your app's icon" in TurboDot's docs.
- A homepage, with `web`: `icon.svg` (a browser tab), `favicon.ico` (what reads no SVG), `apple-touch-icon.png` (an iPhone's home screen) and `og.png` (the picture beside a shared link).

## What every app gets without a fact

- TurboDot's Android library, and the ads and billing libraries when the app turns those TurboDot features on. An app without `ads` ships no ads SDK.
- The back key reaching the app as a key, one activity that keeps running across rotations and size changes, and the keyboard shrinking the window.
- The permission to save to the gallery on Android 9 and older, and the store's GLES 3.0 floor.
- A GNU build id in every native library, and the native symbols inside an app bundle, so the store can read a crash's stack.
- R8 shrinking of the Java.

## Where the project goes

The tool writes the project under `target/turbodot/<crate>/` at every run, and writes only the files whose bytes changed, so Gradle still skips what it built before. Don't edit it: a change goes in the facts.
