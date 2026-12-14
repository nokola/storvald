//! What a page asks to hear (`host.sound`): music that plays on and on
//! until it is stopped. The host carries an ask out
//! (`Program::take_sound_ask`).
//!
//! Needed so a page reaches no sound device itself: the loop plays the
//! asks on a thread of its own (cargo feature `sound`), and a test reads
//! what was asked, and what music plays (`Program::music`), with no
//! sound device and the same every run.

/// Music a program carries inside it: its file's bytes, a name for the
/// log and for tests, and how loud it plays.
///
/// Needed as bytes inside the program so a program that is one file
/// plays its music with no file beside it:
/// `static MENU: Music = Music::new("Menu", include_bytes!("../assets/menu.mp3"));`.
///
/// Gotcha: write it as a `static`, which is in the program once. A
/// `const` may put the file's bytes into the program once for each
/// place that names it.
#[derive(Clone, Copy)]
pub struct Music {
    /// Name in the log's lines and in a test's checks.
    pub name: &'static str,
    /// The file as it is on disk: mp3, ogg (Vorbis) or wav.
    pub bytes: &'static [u8],
    /// How loud: 1.0 as the file is, 0.5 half its amplitude, 0.0 silent.
    pub volume: f32,
}

impl Music {
    /// Music named `name` from a file's `bytes`, as loud as the file is.
    pub const fn new(name: &'static str, bytes: &'static [u8]) -> Music {
        Music { name, bytes, volume: 1.0 }
    }

    /// The same music at `volume` (1.0 as the file is, 0.5 half its
    /// amplitude).
    pub const fn with_volume(self, volume: f32) -> Music {
        Music { volume, ..self }
    }
}

/// Two musics are the same when they have one name, one size and one
/// volume: a program gives each of its musics a name of its own.
///
/// Needed in place of a derive: that would compare a file's megabytes
/// byte by byte, each time a page asks for music that may already play.
impl PartialEq for Music {
    fn eq(&self, other: &Music) -> bool {
        self.name == other.name && self.bytes.len() == other.bytes.len() && self.volume == other.volume
    }
}

/// Name, size and volume: never the file's bytes, which a derive would
/// write out, megabytes of them, into a failed check's message.
impl std::fmt::Debug for Music {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Music({:?}, {} bytes, volume {})", self.name, self.bytes.len(), self.volume)
    }
}

/// One thing a page asked to hear, for the host to carry out: what
/// `Program::take_sound_ask` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundAsk {
    /// Play this music from its start, again and again, fading in, in
    /// place of the music that plays, which fades out.
    PlayMusic(Music),
    /// Fade the music out and stop it.
    StopMusic,
}

/// What a page asks to hear: `host.sound`.
///
/// A program built without the cargo feature `sound`, and a program on
/// a device with no sound, plays nothing: the asks are the same and
/// nothing is heard.
pub struct Sound<'a> {
    pub(crate) asks: &'a mut SoundAsks,
}

impl Sound<'_> {
    /// Plays `music` from its start, again and again, in place of the
    /// music that plays. Both fade, for half a second.
    ///
    /// Gotcha: music that already plays goes on. Asking again for the
    /// same music does not start it again, so a page may ask each time
    /// it shows.
    pub fn play_music(&mut self, music: Music) {
        if self.asks.music == Some(music) {
            return;
        }
        self.asks.music = Some(music);
        self.asks.to_take.push(SoundAsk::PlayMusic(music));
    }

    /// Fades the music out and stops it. Nothing when none plays.
    pub fn stop_music(&mut self) {
        if self.asks.music.take().is_some() {
            self.asks.to_take.push(SoundAsk::StopMusic);
        }
    }

    /// The music that plays: the last one asked for and not stopped.
    ///
    /// Returns `None` when no music plays.
    pub fn music(&self) -> Option<Music> {
        self.asks.music
    }
}

/// The program's sound asks the host has not taken yet, and the music
/// that plays.
#[derive(Default)]
pub(crate) struct SoundAsks {
    /// Asks the host has not taken yet, oldest first. Grows at the first
    /// ask: a program that never asks allocates nothing.
    pub(crate) to_take: Vec<SoundAsk>,
    /// The music that plays: the last one asked for and not stopped.
    pub(crate) music: Option<Music>,
}

#[cfg(test)]
mod tests {
    use super::*;

    static FILE: [u8; 4] = [1, 2, 3, 4];
    const MENU: Music = Music::new("Menu", &FILE);

    #[test]
    fn music_asked_for_twice_starts_once_and_a_stop_stops_once() {
        let mut asks: SoundAsks = SoundAsks::default();
        let mut sound: Sound<'_> = Sound { asks: &mut asks };
        assert_eq!(sound.music(), None);
        sound.stop_music();
        sound.play_music(MENU);
        sound.play_music(MENU);
        assert_eq!(sound.music(), Some(MENU));
        sound.play_music(MENU.with_volume(0.5));
        sound.stop_music();
        sound.stop_music();
        assert_eq!(sound.music(), None);
        assert_eq!(asks.to_take, [SoundAsk::PlayMusic(MENU), SoundAsk::PlayMusic(MENU.with_volume(0.5)), SoundAsk::StopMusic]);
    }

    #[test]
    fn a_music_s_debug_line_holds_no_bytes_of_its_file() {
        assert_eq!(format!("{MENU:?}"), "Music(\"Menu\", 4 bytes, volume 1)");
    }
}
