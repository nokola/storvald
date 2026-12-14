//! Plays what the pages asked to hear (`SoundAsk`) on the device's
//! sound output, through the `kira` crate (cargo feature `sound`).
//!
//! Needed on a thread of its own: opening a sound device takes tens of
//! milliseconds, which a start and a frame do not have. The loop hands
//! an ask over and goes on.

use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use kira::sound::FromFileError;
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween};

use crate::sound::{Music, SoundAsk};

/// How long music takes to fade in, and to fade out.
const MUSIC_FADE: Duration = Duration::from_millis(500);

/// The loop's end of the thread that plays the pages' sound asks.
#[derive(Default)]
pub(crate) struct SoundPlayer {
    /// The way to the thread. `None` until the first ask: a program
    /// that plays nothing opens no sound device and starts no thread.
    to_thread: Option<Sender<SoundAsk>>,
}

impl SoundPlayer {
    /// Hands `ask` to the thread that plays, starting it at the first
    /// ask.
    ///
    /// WARNING: never waits for the sound device.
    pub(crate) fn carry_out(&mut self, ask: SoundAsk) {
        log::info!("TURBODOT_SOUND {ask:?}");
        if self.to_thread.is_none() {
            let (to_thread, asks): (Sender<SoundAsk>, Receiver<SoundAsk>) = mpsc::channel();
            match std::thread::Builder::new().name("turbodot-sound".to_string()).spawn(move || play(asks)) {
                Ok(_) => self.to_thread = Some(to_thread),
                Err(e) => {
                    log::warn!("TURBODOT_SOUND no thread to play on: {e}");
                    return;
                }
            }
        }
        if let Some(to_thread) = &self.to_thread {
            // An error: the thread ended, having found no sound device,
            // and said so in the log.
            let _ = to_thread.send(ask);
        }
    }
}

impl Music {
    /// Reads the head of the music's file as the player does.
    ///
    /// Needed by a test of a program that carries music: bytes this
    /// build cannot play (another format, a broken file) would play
    /// nothing, with one line in the log to say so.
    ///
    /// Returns why the bytes cannot be played.
    pub fn check_playable(&self) -> Result<(), String> {
        StreamingSoundData::from_cursor(Cursor::new(self.bytes)).map(|_| ()).map_err(|e| format!("music `{}` is no sound file that can be played: {e}", self.name))
    }
}

/// A fade of `MUSIC_FADE`.
fn fade() -> Tween {
    Tween { duration: MUSIC_FADE, ..Tween::default() }
}

/// `volume` (1.0 as the file is) as the decibels kira takes.
fn decibels(volume: f32) -> Decibels {
    if volume <= 0.0 { Decibels::SILENCE } else { Decibels(20.0 * volume.log10()) }
}

/// The sound thread: opens the device's sound output, then plays each
/// ask as it comes, until the loop is gone.
fn play(asks: Receiver<SoundAsk>) {
    let mut manager: AudioManager<DefaultBackend> = match AudioManager::new(AudioManagerSettings::default()) {
        Ok(manager) => manager,
        Err(e) => {
            log::warn!("TURBODOT_SOUND no sound output, nothing will be heard: {e}");
            return;
        }
    };
    let mut playing: Option<StreamingSoundHandle<FromFileError>> = None;
    for ask in asks {
        if let Some(mut earlier) = playing.take() {
            earlier.stop(fade());
        }
        if let SoundAsk::PlayMusic(music) = ask {
            playing = start(&mut manager, music);
        }
    }
}

/// Starts `music` from its start, fading in, to play again and again.
/// Read from its bytes a piece at a time, so nothing waits for a whole
/// file to be decoded.
///
/// Returns `None`, with a line in the log, for bytes that are no sound
/// file kira reads.
fn start(manager: &mut AudioManager<DefaultBackend>, music: Music) -> Option<StreamingSoundHandle<FromFileError>> {
    let data: StreamingSoundData<FromFileError> = match StreamingSoundData::from_cursor(Cursor::new(music.bytes)) {
        Ok(data) => data,
        Err(e) => {
            log::warn!("TURBODOT_SOUND music `{}` is no sound file that can be played: {e}", music.name);
            return None;
        }
    };
    match manager.play(data.loop_region(..).volume(decibels(music.volume)).fade_in_tween(fade())) {
        Ok(handle) => Some(handle),
        Err(e) => {
            log::warn!("TURBODOT_SOUND music `{}` cannot be played: {e}", music.name);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of silence as a wav file: 8000 samples a second, one
    /// channel, 16 bits.
    fn silent_wav() -> &'static [u8] {
        let samples: u32 = 8000;
        let mut wav: Vec<u8> = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // one channel
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes()); // bytes a second
        wav.extend_from_slice(&2u16.to_le_bytes()); // bytes a sample
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        wav.resize(wav.len() + samples as usize * 2, 0);
        wav.leak()
    }

    #[test]
    fn a_sound_file_is_playable_and_other_bytes_say_why_not() {
        assert_eq!(Music::new("Silence", silent_wav()).check_playable(), Ok(()));
        let why: String = Music::new("Words", b"these bytes are no sound file").check_playable().expect_err("no sound file");
        assert!(why.starts_with("music `Words` is no sound file that can be played"), "{why}");
    }

    /// Music plays on this machine's sound output: a second after its
    /// start it is past its start. Silent: the file is silence.
    ///
    /// Ignored unless asked for: it needs a sound output, which a build
    /// machine does not have.
    #[test]
    #[ignore = "needs a sound output: run with --include-ignored on a machine that has one"]
    fn music_plays_on_this_machine_s_sound_output() {
        let mut manager: AudioManager<DefaultBackend> = AudioManager::new(AudioManagerSettings::default()).expect("this test needs a sound output");
        let handle: StreamingSoundHandle<FromFileError> = start(&mut manager, Music::new("Silence", silent_wav())).expect("the music starts");
        std::thread::sleep(Duration::from_millis(700));
        assert!(handle.position() > 0.2, "playing: at {} s", handle.position());
    }

    #[test]
    fn a_volume_is_its_decibels() {
        assert_eq!(decibels(1.0), Decibels(0.0));
        assert!((decibels(0.5).0 + 6.0206).abs() < 0.001, "{:?}", decibels(0.5));
        assert_eq!(decibels(0.0), Decibels::SILENCE);
    }
}
