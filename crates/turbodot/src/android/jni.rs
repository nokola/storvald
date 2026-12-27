//! The engine's calls into Java: every PlatformServices method Rust
//! makes (`PlatformServices.kt`), reached through RustBridge; what Java
//! sends comes back through `nativeEmit`, registered here, and waits in a
//! queue until the frame drain.
//!
//! jni 0.22: method names and signatures are compile-time `jni_str!` /
//! `jni_sig!` values, attachment is closure-scoped
//! (`vm.attach_current_thread(|env| …)`), and a Java exception thrown by a
//! callee comes back already caught and cleared as
//! `Error::CaughtJavaException` — the manual exception-clear dance 0.21
//! needed is the library's job now.
//!
//! One JNI rule stays OURS: a Rust panic must never unwind across the JNI
//! boundary (the process would abort) — and even where jni 0.22 catches
//! unwinds itself (`with_env`), the panic hook aborts any panic no
//! `catch_panic` is watching, so every boundary here still wraps in
//! `catch_panic` (the hook must know before the library's catch runs).

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;

use jni::objects::{JByteArray, JByteBuffer, JClass, JIntArray, JObject, JObjectArray, JString};
use jni::refs::Global;
use jni::signature::MethodSignature;
use jni::strings::JNIStr;
use gogo_ui::{Px, PxPerDp};
use jni::{jni_sig, jni_str, Env, EnvUnowned, JValue, JavaVM, NativeMethod};
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::input::{ImeOptions, InputType, TextInputAction, TextInputState, TextSpan};

use super::touch_log::{read_touch_log, SAMPLE_BYTES};
use super::{DecodedImage, PlatformEvent, PlatformTouch};
use crate::panic::catch_panic;
use crate::platform::{PickedImage, SharedImage};

/// Signals queued by `native_emit` (any thread) until the frame drain.
static EVENTS: Mutex<Vec<PlatformEvent>> = Mutex::new(Vec::new());

/// The density TurboDotActivity last forwarded (`density` signal, the dpi
/// bucket); 0 until the first configuration change, when `dp_scale` reads
/// the boot configuration instead. Stored on the JNI thread as the signal
/// lands, read on the frame thread.
static DENSITY_DPI: AtomicI32 = AtomicI32::new(0);

/// The engine's side of the activity: its window's facts and every call
/// into TurboDot's Java.
///
/// Needed so an app on Android reaches the OS through calls of the
/// engine: an app's own Java methods take the same road
/// ([`Android::call_void`] and the rest).
pub struct Android {
    app: AndroidApp,
    /// `None` = the JNI bring-up failed (logged at boot); every platform
    /// method then quietly does nothing instead of ending the process.
    jni: Option<Jni>,
    /// Where `take_touch_samples` reads the samples from. `None` until the
    /// plugin exists and handed its buffer over.
    touch_sample_memory: Mutex<Option<TouchSampleMemory>>,
}

/// The memory of the buffer the Kotlin touch log hands its samples over in
/// (`TouchLog.handedOverBuffer`).
struct TouchSampleMemory {
    /// Keeps the Java buffer alive, and with it the memory at `address`.
    _buffer: Global<JByteBuffer<'static>>,
    address: *const u8,
    capacity_bytes: usize,
}

// SAFETY: `address` is the memory of a direct ByteBuffer that `_buffer` keeps
// alive and that never moves. Java writes it only inside `takeTouchSamples`,
// and this side reads it only right after that call returned, under the
// `touch_sample_memory` lock.
unsafe impl Send for TouchSampleMemory {}

struct Jni {
    vm: JavaVM,
    /// com.nokola.turbodot.RustBridge, loaded through the ACTIVITY's
    /// classloader — FindClass on a native thread sees only system classes.
    bridge_class: Global<JClass<'static>>,
    /// The PlatformServices instance. Fetched lazily: TurboDotActivity
    /// sets it right after super.onCreate, which is what STARTS this
    /// thread — the first frames can run before it exists.
    plugin: Mutex<Option<Global<JObject<'static>>>>,
    /// The parts' Java objects (`PlatformServices.part`) by class name,
    /// asked for at a part's first call. `None`: the app's Android project
    /// has no such library.
    parts: Mutex<Vec<(&'static str, Option<Global<JObject<'static>>>)>>,
}

impl Android {
    /// Brings up the bridge to Java for the activity `app`.
    ///
    /// Gotcha: when that fails it is logged, and every call after it does
    /// nothing, so the app runs without Java's side.
    pub fn new(app: AndroidApp) -> Android {
        let jni = match Jni::bring_up(&app) {
            Ok(jni) => Some(jni),
            Err(e) => {
                log::warn!("TURBODOT_JNI bring-up failed, platform calls disabled: {e}");
                None
            }
        };
        Android { app, jni, touch_sample_memory: Mutex::new(None) }
    }
}

impl Jni {
    fn bring_up(app: &AndroidApp) -> Result<Jni, String> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) };
        let bridge_class = vm
            .attach_current_thread(|env: &mut Env| -> jni::errors::Result<Global<JClass<'static>>> {
                let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
                let loader = env.call_method(&activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
                let name = env.new_string("com.nokola.turbodot.RustBridge")?;
                let class_obj = env.call_method(&loader, jni_str!("loadClass"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"), &[JValue::Object(&name)])?.l()?;
                let class: JClass = env.cast_local::<JClass>(class_obj)?;
                // Safety: `native_emit` matches the declared signature, and
                // nativeEmit is a static method (JClass second parameter).
                unsafe {
                    env.register_native_methods(
                        &class,
                        &[NativeMethod::from_raw_parts(
                            jni_str!("nativeEmit"),
                            jni_str!("(Ljava/lang/String;[Ljava/lang/String;)V"),
                            native_emit as *mut c_void,
                        )],
                    )?;
                }
                // Flushes the signals that fired before registration existed.
                env.call_static_method(&class, jni_str!("onNativeReady"), jni_sig!("()V"), &[])?;
                env.new_global_ref(&class)
            })
            .map_err(|e: jni::errors::Error| e.to_string())?;
        log::info!("TURBODOT_JNI bridge registered");
        Ok(Jni { vm, bridge_class, plugin: Mutex::new(None), parts: Mutex::new(Vec::new()) })
    }

    /// One static bridge call taking a string (clipboardSet): attach,
    /// call, log-and-swallow errors like `with_plugin`.
    fn bridge_static_set(&self, name: &'static JNIStr, arg: &str) {
        let result = self.vm.attach_current_thread(|env: &mut Env| -> jni::errors::Result<()> {
            let s = env.new_string(arg)?;
            env.call_static_method(&self.bridge_class, name, jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&s)])?;
            Ok(())
        });
        if let Err(e) = result {
            log::warn!("TURBODOT_JNI {}: {e}", name.to_str());
        }
    }

    /// One static bridge call returning a string (clipboardGet); `None`
    /// = empty or a logged JNI error.
    fn bridge_static_get(&self, name: &'static JNIStr) -> Option<String> {
        let result = self.vm.attach_current_thread(|env: &mut Env| -> jni::errors::Result<String> {
            let obj = env.call_static_method(&self.bridge_class, name, jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
            if obj.is_null() {
                return Ok(String::new());
            }
            let s = env.cast_local::<JString>(obj)?;
            Ok(String::from(s.mutf8_chars(env)?))
        });
        match result {
            Ok(t) if !t.is_empty() => Some(t),
            Ok(_) => None,
            Err(e) => {
                log::warn!("TURBODOT_JNI {}: {e}", name.to_str());
                None
            }
        }
    }

    /// Paints one emoji cluster through the bridge's `renderEmoji`:
    /// `[w, h, left, top, ARGB...]` from Android's text stack, turned into
    /// the engine's straight RGBA rows.
    ///
    /// Needed because the Rust rasterizer reads no COLRv1 font, the format
    /// Android 13+ ships its emoji in — Android paints them for us.
    ///
    /// Returns `None` for nothing drawn, a bad header, or a logged JNI
    /// error (the engine then tries swash).
    fn bridge_render_emoji(&self, text: &str, px: f32) -> Option<gogo_text::HostColorGlyph> {
        let result = self.vm.attach_current_thread(|env: &mut Env| -> jni::errors::Result<Option<gogo_text::HostColorGlyph>> {
            let s = env.new_string(text)?;
            let obj = env.call_static_method(&self.bridge_class, jni_str!("renderEmoji"), jni_sig!("(Ljava/lang/String;F)[I"), &[JValue::Object(&s), JValue::Float(px)])?.l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let arr = env.cast_local::<JIntArray>(obj)?;
            let mut buf = vec![0i32; arr.len(env)?];
            arr.get_region(env, 0, &mut buf)?;
            Ok(host_glyph_from_argb(&buf))
        });
        match result {
            Ok(g) => g,
            Err(e) => {
                log::warn!("TURBODOT_JNI renderEmoji: {e}");
                None
            }
        }
    }

    /// One plugin call: attach, fetch the plugin, run `f`. `None` = no
    /// plugin yet, a JNI error / caught Java exception (logged), or a
    /// caught panic. The plugin lock is held across the call — fine, the
    /// frame loop is the only caller today.
    fn with_plugin<T>(&self, what: &'static JNIStr, f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
        let caught = catch_panic(|| -> Option<T> {
            let result = self.vm.attach_current_thread(|env: &mut Env| -> jni::errors::Result<Option<T>> {
                let mut cached = self.plugin.lock().unwrap();
                if cached.is_none() {
                    let obj = env
                        .call_static_method(&self.bridge_class, jni_str!("getPlugin"), jni_sig!("()Lcom/nokola/turbodot/PlatformServices;"), &[])?
                        .l()?;
                    if obj.is_null() {
                        // Not an error: TurboDotActivity.onCreate has not
                        // reached setPlugin.
                        return Ok(None);
                    }
                    *cached = Some(env.new_global_ref(&obj)?);
                }
                f(env, cached.as_ref().unwrap().as_obj()).map(Some)
            });
            match result {
                Ok(v) => v,
                Err(e) => {
                    log::warn!("TURBODOT_JNI {}: {e}", what.to_str());
                    None
                }
            }
        });
        caught.ok().flatten()
    }

    /// Runs `f` on the Java object of the part `part` (a class name,
    /// `com.nokola.turbodot.ads.Ads`), asked of the plugin at its first
    /// call.
    ///
    /// Returns `None` before the plugin exists, when the app's Android
    /// project has no such part (logged once), or when the call failed
    /// (logged).
    fn with_part<T>(&self, part: &'static str, what: &'static JNIStr, f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
        self.with_plugin(what, |env, plugin| {
            let mut parts = self.parts.lock().unwrap();
            let at: usize = match parts.iter().position(|(name, _)| *name == part) {
                Some(at) => at,
                None => {
                    let class_name = env.new_string(part)?;
                    let object = env.call_method(plugin, jni_str!("part"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"), &[JValue::Object(&class_name)])?.l()?;
                    let object: Option<Global<JObject<'static>>> = if object.is_null() {
                        log::warn!("TURBODOT_JNI no part {part} in this app: its Android library is not in the app's project");
                        None
                    } else {
                        Some(env.new_global_ref(&object)?)
                    };
                    parts.push((part, object));
                    parts.len() - 1
                }
            };
            match &parts[at].1 {
                Some(object) => f(env, object.as_obj()).map(Some),
                None => Ok(None),
            }
        })
        .flatten()
    }
}

/// A plugin-call argument; strings and byte arrays become Java objects at
/// call time (they need a live env).
pub enum JavaArg<'a> {
    Str(&'a str),
    Int(i32),
    Float(f32),
    Bool(bool),
    Bytes(&'a [u8]),
}

/// Builds the JValues (objects held alive in `holders`) and makes the call.
fn call_raw<'l>(env: &mut Env<'l>, plugin: &JObject, name: &JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> jni::errors::Result<jni::JValueOwned<'l>> {
    let mut holders: Vec<JObject> = Vec::new();
    for a in args {
        match a {
            JavaArg::Str(s) => holders.push(env.new_string(s)?.into()),
            JavaArg::Bytes(b) => holders.push(env.byte_array_from_slice(b)?.into()),
            _ => {}
        }
    }
    let mut next_holder = 0;
    let jvals: Vec<JValue> = args
        .iter()
        .map(|a| match a {
            JavaArg::Str(_) | JavaArg::Bytes(_) => {
                let v = JValue::Object(&holders[next_holder]);
                next_holder += 1;
                v
            }
            JavaArg::Int(i) => JValue::Int(*i),
            JavaArg::Float(f) => JValue::Float(*f),
            JavaArg::Bool(b) => JValue::Bool(*b),
        })
        .collect();
    env.call_method(plugin, name, sig, &jvals)
}

/// `RustBridge.nativeEmit` — the one entry Java has into this library.
extern "system" fn native_emit<'l>(mut unowned: EnvUnowned<'l>, _class: JClass<'l>, name: JString<'l>, args: JObjectArray<'l, JString<'l>>) {
    // catch_panic OUTSIDE with_env: with_env catches unwinds too, but the
    // panic hook aborts first unless our own catch is on record.
    let _ = catch_panic(|| {
        unowned
            .with_env(|env| -> jni::errors::Result<()> {
                let signal = String::from(name.mutf8_chars(env)?);
                let len = args.len(env)?;
                let mut fields: Vec<String> = Vec::new();
                for i in 0..len {
                    let s: JString = args.get_element(env, i)?;
                    fields.push(if s.is_null() { String::new() } else { String::from(s.mutf8_chars(env)?) });
                }
                match PlatformEvent::parse(&signal, &fields) {
                    Some(event) => {
                        // px per dp is the platform's fact (`dp_scale`): the
                        // new density lands here; the queued copy is for
                        // the app, which may log it.
                        if let PlatformEvent::DensityChanged { dpi } = &event {
                            DENSITY_DPI.store(*dpi, Ordering::Relaxed);
                        }
                        EVENTS.lock().unwrap().push(event)
                    }
                    // Malformed must be loud: a silently dropped completion
                    // strands whatever flow is waiting on it.
                    None => log::warn!("TURBODOT_ANDROID malformed signal {signal} {fields:?}"),
                }
                Ok(())
            })
            .resolve::<jni::errors::LogErrorAndDefault>()
    });
}

impl Android {
    /// Calls the plugin's method `name` that returns nothing. Nothing
    /// happens before the plugin exists or when the JNI bring-up failed.
    pub fn call_void(&self, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) {
        self.jni.as_ref().and_then(|j| {
            j.with_plugin(name, |env, plugin| {
                call_raw(env, plugin, name, sig, args)?;
                Ok(())
            })
        });
    }

    /// As [`Android::call_void`], for a method that returns a boolean;
    /// `None` when no call was made or it failed (logged).
    pub fn call_bool(&self, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<bool> {
        self.jni.as_ref()?.with_plugin(name, |env, plugin| call_raw(env, plugin, name, sig, args)?.z())
    }

    /// As [`Android::call_bool`], for an int.
    pub fn call_int(&self, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<i32> {
        self.jni.as_ref()?.with_plugin(name, |env, plugin| call_raw(env, plugin, name, sig, args)?.i())
    }

    /// As [`Android::call_bool`], for a float.
    pub fn call_float(&self, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<f32> {
        self.jni.as_ref()?.with_plugin(name, |env, plugin| call_raw(env, plugin, name, sig, args)?.f())
    }

    /// As [`Android::call_bool`], for a string; Java's null is "".
    pub fn call_string(&self, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<String> {
        self.jni.as_ref()?.with_plugin(name, |env, plugin| {
            let obj = call_raw(env, plugin, name, sig, args)?.l()?;
            if obj.is_null() {
                return Ok(String::new());
            }
            let s = env.cast_local::<JString>(obj)?;
            Ok(String::from(s.mutf8_chars(env)?))
        })
    }

    /// Calls the method `name` that returns nothing on the Java object of
    /// the part `part` (its class name, `com.nokola.turbodot.ads.Ads`).
    ///
    /// Needed by a part an app turns on (ads, billing): its Java is a
    /// library of its own, and the plugin makes its object
    /// (`PlatformServices.part`). Nothing happens when the app's Android
    /// project has no such library (logged once).
    pub fn call_part_void(&self, part: &'static str, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) {
        self.jni.as_ref().and_then(|j| {
            j.with_part(part, name, |env, object| {
                call_raw(env, object, name, sig, args)?;
                Ok(())
            })
        });
    }

    /// As [`Android::call_part_void`], for a method that returns a boolean;
    /// `None` when no call was made or it failed (logged).
    pub fn call_part_bool(&self, part: &'static str, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<bool> {
        self.jni.as_ref()?.with_part(part, name, |env, object| call_raw(env, object, name, sig, args)?.z())
    }

    /// As [`Android::call_part_bool`], for a float.
    pub fn call_part_float(&self, part: &'static str, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<f32> {
        self.jni.as_ref()?.with_part(part, name, |env, object| call_raw(env, object, name, sig, args)?.f())
    }

    /// As [`Android::call_bool`], for a byte array; Java's null is empty.
    pub fn call_bytes(&self, name: &'static JNIStr, sig: &MethodSignature, args: &[JavaArg]) -> Option<Vec<u8>> {
        self.jni.as_ref()?.with_plugin(name, |env, plugin| {
            let obj = call_raw(env, plugin, name, sig, args)?.l()?;
            if obj.is_null() {
                return Ok(Vec::new());
            }
            let arr = env.cast_local::<JByteArray>(obj)?;
            env.convert_byte_array(&arr)
        })
    }
}

/// `renderEmoji`'s `[w, h, left, top, ARGB...]` as the engine's glyph:
/// Android's ARGB ints (alpha in the top byte, straight color) become
/// RGBA bytes row by row. `None` for a header the pixels do not match.
fn host_glyph_from_argb(raw: &[i32]) -> Option<gogo_text::HostColorGlyph> {
    let [w, h, left, top, pixels @ ..] = raw else { return None };
    let (w, h) = (u32::try_from(*w).ok()?, u32::try_from(*h).ok()?);
    if pixels.len() != (w * h) as usize {
        return None;
    }
    let mut rgba: Vec<u8> = Vec::with_capacity(pixels.len() * 4);
    for p in pixels {
        let argb = *p as u32;
        rgba.extend_from_slice(&[(argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8]);
    }
    Some(gogo_text::HostColorGlyph { width: w, height: h, left: *left, top: *top, rgba })
}

impl Android {
    /// The app's own folder, made if missing.
    ///
    /// WARNING: an app's saved files live here, so the order (Android's
    /// external files dir first, the internal one only when the OS gives
    /// no external dir) must never change: an update would lose them.
    pub fn data_dir(&self) -> PathBuf {
        let dir = self.app.external_data_path().or_else(|| self.app.internal_data_path()).unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    /// The system UI language as a lowercase id with its country when
    /// the OS has one: "de", "pt-BR" becomes "pt-br". An app matches the
    /// country form first, then the bare language.
    pub fn lang(&self) -> Option<String> {
        let c = self.app.config();
        let lang = c.language()?;
        match c.country() {
            Some(country) => Some(format!("{}-{}", lang.to_lowercase(), country.to_lowercase())),
            None => Some(lang.to_lowercase()),
        }
    }

    /// Device pixels per Android dp: the dpi bucket / 160. `None` when
    /// Android says nothing.
    pub fn dp_scale(&self) -> Option<PxPerDp> {
        // The density is the dpi bucket (160 = mdpi); 0 or absent =
        // unknown. The boot value is the
        // glue's configuration; every later one is TurboDotActivity's
        // onConfigurationChanged forward, because the glue's copy keeps the
        // boot density through a change: at 420 -> 240 dpi nothing
        // recalculated and every control kept its old pixel size (resizable
        // emulator, tablet preset, 2026-09-16).
        let live: i32 = DENSITY_DPI.load(Ordering::Relaxed);
        let dpi: i32 = if live > 0 { live } else { self.app.config().density().filter(|d| *d > 0)? as i32 };
        Some(PxPerDp(dpi as f32 / 160.0))
    }

    /// True when the person asked Android for no animations
    /// (`PlatformServices.isLessMotionAsked`). False before the plugin
    /// exists.
    pub fn is_less_motion_asked(&self) -> bool {
        self.call_bool(jni_str!("isLessMotionAsked"), &jni_sig!("()Z"), &[]).unwrap_or(false)
    }

    /// The screen orientation the app asked Android for: an
    /// `ActivityInfo.SCREEN_ORIENTATION_*` code. `None` before the plugin
    /// exists.
    pub fn requested_orientation(&self) -> Option<i32> {
        self.call_int(jni_str!("getRequestedOrientation"), &jni_sig!("()I"), &[])
    }

    /// Raises or dismisses the soft keyboard.
    pub fn show_soft_keyboard(&self, shown: bool) {
        // GameActivity's own IME door (GameTextInput under the hood) —
        // no plugin call. Explicit show/hide both ways: the implicit
        // flavors leave the keyboard standing when the request that
        // raised it was explicit.
        if shown {
            self.app.show_soft_input(false);
        } else {
            self.app.hide_soft_input(false);
        }
    }

    /// Puts `text` on the system clipboard.
    pub fn clipboard_set(&self, text: &str) {
        if let Some(jni) = &self.jni {
            jni.bridge_static_set(jni_str!("clipboardSet"), text);
        }
    }

    /// The system clipboard's text; `None` when empty, not text, or
    /// unreadable. Android 10+ lets only the focused app read it, which a
    /// paste always is.
    pub fn clipboard_get(&self) -> Option<String> {
        self.jni.as_ref()?.bridge_static_get(jni_str!("clipboardGet"))
    }

    /// The phone maker's own emoji file first (Samsung draws its own
    /// art, and Android paints with it), then Android's: the COLRv1 file
    /// of Android 13+ (shaping needs only its cmap and advances) and the
    /// bitmap file older builds carry. Only files that exist.
    pub fn emoji_font_files(&self) -> Vec<PathBuf> {
        ["/system/fonts/SamsungColorEmoji.ttf", "/system/fonts/NotoColorEmoji.ttf", "/system/fonts/NotoColorEmojiLegacy.ttf"].iter().map(PathBuf::from).filter(|p| p.exists()).collect()
    }

    /// Paints one emoji cluster at font size `size` with Android's own
    /// text stack: the keyboard's emoji on every Android version and
    /// phone maker. `None` when nothing was drawn.
    pub fn render_color_glyph(&self, text: &str, size: Px) -> Option<gogo_text::HostColorGlyph> {
        self.jni.as_ref()?.bridge_render_emoji(text, size.0)
    }

    /// Seeds the IME's text and selection (in chars) from the field that
    /// takes the caret, so backspace and autocorrect act on its real
    /// text.
    pub fn ime_seed(&self, text: &str, start: usize, end: usize) {
        // The WRITE half of GameTextInput is safe (the READ half —
        // text_input_state — crashes on the empty state's null text,
        // android-activity 0.6.1; edits come back through TurboDotActivity's
        // stateChanged forward instead). The span arrives in CHARS and
        // Java wants UTF-16 code units — converted HERE, the unit
        // boundary (an unconverted emoji index lands mid-surrogate and
        // wedges the IME).
        let span = TextSpan { start: super::utf16_from_chars(text, start), end: super::utf16_from_chars(text, end) };
        self.app.set_text_input_state(TextInputState { text: text.to_string(), selection: span, compose_region: None });
        self.app.set_ime_editor_info(InputType::TYPE_CLASS_TEXT, TextInputAction::Done, ImeOptions::empty());
    }

    /// Everything Java sent since the last call, oldest first. Called
    /// once a frame; Java queues from any thread.
    pub fn drain_events(&self) -> Vec<PlatformEvent> {
        std::mem::take(&mut *EVENTS.lock().unwrap())
    }

    /// The Android API level; 0 before the plugin exists.
    pub fn sdk_int(&self) -> i32 {
        self.call_int(jni_str!("getSdkInt"), &jni_sig!("()I"), &[]).unwrap_or(0)
    }

    /// Opens `url` in its handler: a browser for https, the mail app for
    /// mailto:.
    pub fn open_url(&self, url: &str) {
        self.call_void(jni_str!("openUrl"), &jni_sig!("(Ljava/lang/String;)V"), &[JavaArg::Str(url)]);
    }

    /// Whether `permission` (its full Android name) is granted now.
    pub fn has_permission(&self, permission: &str) -> bool {
        self.call_bool(jni_str!("hasPermission"), &jni_sig!("(Ljava/lang/String;)Z"), &[JavaArg::Str(permission)]).unwrap_or(false)
    }

    /// Shows Android's grant dialog; the answer comes as
    /// `PlatformEvent::PermissionResult`.
    pub fn request_permission(&self, permission: &str) {
        self.call_void(jni_str!("requestPermission"), &jni_sig!("(Ljava/lang/String;)V"), &[JavaArg::Str(permission)]);
    }

    /// Keeps the screen in the rotation it shows now (`is_locked`), or lets
    /// it turn again.
    pub fn lock_orientation(&self, is_locked: bool) {
        self.call_void(jni_str!("lockOrientation"), &jni_sig!("(Z)V"), &[JavaArg::Bool(is_locked)]);
    }

    /// `true` swaps Android's rotate animation for a crossfade; `false`
    /// gives the default back.
    pub fn set_rotation_crossfade(&self, is_on: bool) {
        self.call_void(jni_str!("setRotationCrossfade"), &jni_sig!("(Z)V"), &[JavaArg::Bool(is_on)]);
    }

    /// Saves `bytes` into the gallery, under Pictures/`album_name`; the
    /// answer comes as `PlatformEvent::SaveImageCompleted`.
    pub fn save_image_to_gallery(&self, display_name: &str, mime_type: &str, album_name: &str, bytes: &[u8]) {
        self.call_void(
            jni_str!("saveImageToGallery"),
            &jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[B)V"),
            &[JavaArg::Str(display_name), JavaArg::Str(mime_type), JavaArg::Str(album_name), JavaArg::Bytes(bytes)],
        );
    }

    /// Deletes a gallery item this app saved; whether it is gone.
    pub fn delete_media_uri(&self, uri: &str) -> bool {
        self.call_bool(jni_str!("deleteMediaUri"), &jni_sig!("(Ljava/lang/String;)Z"), &[JavaArg::Str(uri)]).unwrap_or(false)
    }

    /// The bytes of a gallery or document item (a save answers with a
    /// content URI, which no file call opens); empty when it fails.
    pub fn read_media_uri(&self, uri: &str) -> Vec<u8> {
        self.call_bytes(jni_str!("readMediaUri"), &jni_sig!("(Ljava/lang/String;)[B"), &[JavaArg::Str(uri)]).unwrap_or_default()
    }

    /// Opens Android's "save as" screen for `bytes`; the answer comes as
    /// `PlatformEvent::SaveImageCompleted`, the place's URI as its path.
    pub fn save_image_to_chosen_place(&self, display_name: &str, mime_type: &str, bytes: &[u8]) {
        self.call_void(
            jni_str!("saveImageToChosenPlace"),
            &jni_sig!("(Ljava/lang/String;Ljava/lang/String;[B)V"),
            &[JavaArg::Str(display_name), JavaArg::Str(mime_type), JavaArg::Bytes(bytes)],
        );
    }

    /// The answer the app has not taken yet, as kind and fields on lines;
    /// "" when none. How a new process learns that a screen of Android's
    /// answered after Android ended the old one.
    pub fn pending_completion_if_any(&self) -> String {
        self.call_string(jni_str!("getPendingCompletionIfAny"), &jni_sig!("()Ljava/lang/String;"), &[]).unwrap_or_default()
    }

    /// Forgets the answer `pending_completion_if_any` gave: the app took
    /// it.
    pub fn acknowledge_completion(&self) {
        self.call_void(jni_str!("acknowledgeCompletion"), &jni_sig!("()V"), &[]);
    }

    /// True when Android made the activity again after it ended the app
    /// in the background (the activity came back with its saved state).
    pub fn was_recreated(&self) -> bool {
        self.call_bool(jni_str!("wasRecreated"), &jni_sig!("()Z"), &[]).unwrap_or(false)
    }

    /// Opens the photo picker; the answer comes as
    /// `PlatformEvent::SelectImageCompleted`.
    pub fn select_image(&self) {
        self.call_void(jni_str!("selectImage"), &jni_sig!("()V"), &[]);
    }

    /// Opens the camera; the answer comes as
    /// `PlatformEvent::CaptureCameraCompleted`.
    pub fn capture_camera(&self) {
        self.call_void(jni_str!("captureCamera"), &jni_sig!("()V"), &[]);
    }

    /// Opens Android's share sheet with the picture at `file_path`.
    pub fn share_image(&self, file_path: &str, mime_type: &str, subject: &str, body: &str) {
        self.call_void(
            jni_str!("shareImage"),
            &jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
            &[JavaArg::Str(file_path), JavaArg::Str(mime_type), JavaArg::Str(subject), JavaArg::Str(body)],
        );
    }

    /// Opens a mail to `to` with a fresh device log attached, its file
    /// named after the app's version.
    ///
    /// Returns false when the log could not even be started.
    pub fn mail_log(&self, to: &str, subject: &str, body: &str) -> bool {
        self.call_bool(
            jni_str!("mailLog"),
            &jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z"),
            &[JavaArg::Str(to), JavaArg::Str(subject), JavaArg::Str(body)],
        )
        .unwrap_or(false)
    }

    /// The store link `open_store_page` would open, for a test that must
    /// not open the store; "" `app_id` is this app.
    pub fn debug_store_page_uri(&self, app_id: &str) -> String {
        self.call_string(jni_str!("debugStorePageUri"), &jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"), &[JavaArg::Str(app_id)]).unwrap_or_default()
    }

    /// Opens the page of the app whose id is `app_id` in Play's app, else
    /// on Play's web site.
    pub fn open_store_page(&self, app_id: &str) {
        self.call_void(jni_str!("openStorePage"), &jni_sig!("(Ljava/lang/String;)V"), &[JavaArg::Str(app_id)]);
    }

    /// Sends the app to the background, as the home key does.
    pub fn move_to_background(&self) {
        self.call_void(jni_str!("moveToBackground"), &jni_sig!("()V"), &[]);
    }

    /// The picture another app shared or opened into this one, once per
    /// share; `None` when nothing was shared.
    pub fn shared_image_if_any(&self) -> Option<SharedImage> {
        // "path\nexifDegrees", "unreadable" = the copy failed, "" = nothing
        // shared (PlatformServices.SHARED_IMAGE_UNREADABLE, keep in sync).
        let packed = self.call_string(jni_str!("getSharedImageIfAny"), &jni_sig!("()Ljava/lang/String;"), &[]).unwrap_or_default();
        if packed == "unreadable" {
            return Some(SharedImage::Unreadable);
        }
        let (path, exif) = packed.split_once('\n')?;
        Some(SharedImage::Ready(PickedImage { path: PathBuf::from(path), rotation_degrees: exif.trim().parse().unwrap_or(0) }))
    }

    /// Decodes the picture at `path` on Android's side, its long side at
    /// most `dimension_limit` (0: any), with no full-size copy in memory.
    pub fn decode_image_downscaled(&self, path: &str, dimension_limit: u32) -> Option<DecodedImage> {
        // RGBA + a 12-byte little-endian TRAILER (width, height, exif) — the
        // Kotlin encoder's shape, keep in sync. The header trails because
        // Android 9 and older corrupt and free the array when the pixels are
        // copied in at a non-zero buffer position (see decodeImageDownscaled).
        let packed = self.call_bytes(jni_str!("decodeImageDownscaled"), &jni_sig!("(Ljava/lang/String;I)[B"), &[JavaArg::Str(path), JavaArg::Int(dimension_limit as i32)])?;
        if packed.len() < 12 {
            return None;
        }
        let pixel_bytes = packed.len() - 12;
        let int = |i: usize| u32::from_le_bytes(packed[pixel_bytes + i..pixel_bytes + i + 4].try_into().unwrap());
        let (width, height, exif_degrees) = (int(0), int(4), int(8));
        if pixel_bytes != (width * height * 4) as usize {
            log::warn!("TURBODOT_ANDROID decode {path}: {width}x{height} but {pixel_bytes} pixel bytes");
            return None;
        }
        let mut rgba: Vec<u8> = packed;
        rgba.truncate(pixel_bytes);
        Some(DecodedImage { width, height, exif_degrees, rgba })
    }

    /// Takes every touch sample the screen took since the last call into
    /// `into`, oldest first, each with the time the screen took it.
    ///
    /// Needed because winit hands on one place per Android touch event and
    /// no time: a fast swipe has far more samples than frames.
    pub fn take_touch_samples(&self, into: &mut Vec<PlatformTouch>) {
        let Some(jni) = self.jni.as_ref() else { return };
        let mut memory = self.touch_sample_memory.lock().unwrap();
        if memory.is_none() {
            // Before the first take: samples taken with nowhere to read
            // them from would be lost.
            *memory = jni.with_plugin(jni_str!("getTouchSampleBuffer"), |env, plugin| {
                let object = env.call_method(plugin, jni_str!("getTouchSampleBuffer"), jni_sig!("()Ljava/nio/ByteBuffer;"), &[])?.l()?;
                let buffer = env.cast_local::<JByteBuffer>(object)?;
                let address: *const u8 = env.get_direct_buffer_address(&buffer)?;
                let capacity_bytes: usize = env.get_direct_buffer_capacity(&buffer)?;
                Ok(TouchSampleMemory { _buffer: env.new_global_ref(&buffer)?, address, capacity_bytes })
            });
        }
        let Some(memory) = memory.as_ref() else { return };
        let sample_count: usize = self.call_int(jni_str!("takeTouchSamples"), &jni_sig!("()I"), &[]).unwrap_or(0).max(0) as usize;
        if sample_count == 0 {
            return;
        }
        let byte_count: usize = (sample_count * SAMPLE_BYTES).min(memory.capacity_bytes);
        // SAFETY: `takeTouchSamples` wrote `sample_count` whole samples at
        // the buffer's start and returned; Java writes the buffer nowhere
        // else, and the lock keeps a second take out until the read ends.
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(memory.address, byte_count) };
        read_touch_log(bytes, into);
    }

    /// Test instrument: one made-up touch through the activity's
    /// `dispatchTouchEvent`, the road a real finger takes.
    pub fn debug_dispatch_touch(&self, action: i32, x: f32, y: f32) {
        self.call_void(jni_str!("debugDispatchTouch"), &jni_sig!("(IFF)V"), &[JavaArg::Int(action), JavaArg::Float(x), JavaArg::Float(y)]);
    }

    /// Blocks the calling thread until the user touches the screen or
    /// turns the phone (the idle wait).
    pub fn wait_for_user_activity(&self) {
        self.call_void(jni_str!("waitForUserActivity"), &jni_sig!("()V"), &[]);
    }

    /// As `wait_for_user_activity`, for at most `timeout_ms` (-1: no
    /// limit); whether the user did something.
    pub fn wait_for_user_activity_or_timeout(&self, timeout_ms: i32) -> bool {
        self.call_bool(jni_str!("waitForUserActivityOrTimeout"), &jni_sig!("(I)Z"), &[JavaArg::Int(timeout_ms)]).unwrap_or(true)
    }

    /// The app handled the rotation the idle wait's sensor saw coming:
    /// the wait may block again.
    pub fn confirm_handled_orientation_change(&self) {
        self.call_void(jni_str!("confirmHandledOrientationChange"), &jni_sig!("()V"), &[]);
    }

    /// Test instrument: a made-up touch after `delay_ms`, sent by
    /// Android, which wakes a thread in the idle wait.
    pub fn debug_wake_after_ms(&self, delay_ms: i32) {
        self.call_void(jni_str!("debugWakeAfterMs"), &jni_sig!("(I)V"), &[JavaArg::Int(delay_ms)]);
    }
}
