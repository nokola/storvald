//! The drawing of each effect of `EFFECTS`: which sign is where, how light and
//! how large, `t` seconds after the effect began.
//!
//! Each fills a box of 72 x 28 (`WIDTH`, `HEIGHT`). A sign is placed by its
//! middle across and by its foot, the line that letters stand on. Most effects
//! are three rows of twelve small signs (`at_cell`), or one row of larger ones.
//!
//! WARNING: an effect shows beside a command that runs. Draw nothing that a
//! person could take for a fact about it: no command, no file, no line of code
//! to fix, no count of tests.

use super::signs::Signs;

/// Signs that say nothing, for what is scrambled.
const NOISE: &[u8] = b"!<>/[]{}=+*^?#%&$01x7:;~|";
const HEX: &[u8] = b"0123456789ABCDEF";
const BITS: &[u8] = b"01";
const CAPITALS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The size of the signs in three rows.
const SMALL: f64 = 9.0;

/// A number from 0 up to 1 that looks random: the same one for the same `a` and
/// `b`.
fn chance(a: f64, b: f64) -> f64 {
    let wild: f64 = (a * 127.1 + b * 311.7).sin() * 43758.5453;
    wild - wild.floor()
}

/// One of `signs`, picked by `a` and `b` as `chance` picks.
fn any_of(signs: &[u8], a: f64, b: f64) -> char {
    char::from(signs[(chance(a + 3.0, b + 1.0) * signs.len() as f64) as usize])
}

fn noise(a: f64, b: f64) -> char {
    any_of(NOISE, a, b)
}

/// 0, 1, 2 … before `count`.
fn upto(count: u8) -> impl Iterator<Item = f64> {
    (0..count).map(f64::from)
}

/// The cells of three rows of twelve: column and row.
fn cells() -> impl Iterator<Item = (f64, f64)> {
    upto(3).flat_map(|row| upto(12).map(move |column| (column, row)))
}

/// The letters of `words`, each with its place among them.
fn letters(words: &str) -> impl Iterator<Item = (f64, char)> + '_ {
    words.chars().enumerate().map(|(at, letter)| (at as f64, letter))
}

/// Whether `x` is in an odd one of the steps 0 to 1, 1 to 2, …: what blinks is
/// lit then.
fn is_odd(x: f64) -> bool {
    x.floor().rem_euclid(2.0) == 1.0
}

/// `if_so` where `is_it`, else `if_not`: how light a sign is.
fn pick(is_it: bool, if_so: f64, if_not: f64) -> f64 {
    if is_it { if_so } else { if_not }
}

/// Slow, fast, slow again on the way from 0 to 1.
fn ease(way: f64) -> f64 {
    way * way * (3.0 - 2.0 * way)
}

/// The digit of `number` that counts `tens`: 1, 10, 100.
fn digit(number: f64, tens: f64) -> char {
    char::from(b'0' + (number / tens).floor().rem_euclid(10.0) as u8)
}

impl Signs<'_, '_> {
    /// A small sign in `column` of 12 and `row` of 3.
    fn at_cell(&mut self, sign: char, column: f64, row: f64, light: f64) {
        self.put(sign, 4.0 + column * 6.0, 8.0 + row * 8.0, light, SMALL);
    }

    /// `words` from `x` on, a letter each `step`.
    fn word(&mut self, words: &str, x: f64, step: f64, foot: f64, light: f64, size: f64) {
        for (at, letter) in letters(words) {
            self.put(letter, x + at * step, foot, light, size);
        }
    }
}

/// SYSTEM ACTIVE over a lane of signs that run by.
pub fn system_active(out: &mut Signs<'_, '_>, t: f64) {
    let run: f64 = (t * 13.0).floor();
    out.word("SYSTEM", 5.0, 6.2, 8.0, 1.0, SMALL);
    out.word("ACTIVE", 5.0, 6.2, 16.5, 1.0, SMALL);
    for at in upto(11).filter(|at| chance(at + run, 2.0) > 0.25) {
        out.put(noise(at + run, 9.0), 5.0 + at * 6.2, 25.0, 0.15 + at * 0.08, SMALL);
    }
}

/// Eight wheels turn, and stop one after the other.
pub fn lock_picking(out: &mut Signs<'_, '_>, t: f64) {
    let (round, u): (f64, f64) = ((t / 5.0).floor(), t % 5.0);
    for at in upto(8) {
        let (stops, x): (f64, f64) = (0.5 + at * 0.36, 5.0 + at * 9.0);
        if u < stops {
            let turned: f64 = t * (9.0 + at);
            let (face, way): (f64, f64) = (turned.floor(), turned.fract());
            out.put(any_of(HEX, at, face), x, 23.0 - way * 9.0, 0.5 * (1.0 - way), 13.0);
            out.put(any_of(HEX, at, face + 1.0), x, 32.0 - way * 9.0, 0.5 * way, 13.0);
            continue;
        }
        let light: f64 = if u > 3.3 && u < 3.9 && is_odd(u * 10.0) { 0.25 } else { ((5.0 - u) / 0.4).min(1.0) };
        out.put(any_of(HEX, at, round + 50.0), x, 19.0, light, 13.0);
        if u - stops < 0.18 {
            out.put('_', x, 22.0, 1.0, 13.0);
        }
    }
}

/// Three lanes of signs, each faster than the one over it.
pub fn three_lanes(out: &mut Signs<'_, '_>, t: f64) {
    for (column, row) in cells() {
        let run: f64 = column + (t * (7.0 + row * 3.3)).floor();
        if chance(run, row + 2.0) > 0.3 {
            out.at_cell(noise(run, row + 9.0), column, row, 0.15 + column * 0.075);
        }
    }
}

/// Three rows of signs fall into place, one after the other.
pub fn three_locks(out: &mut Signs<'_, '_>, t: f64) {
    let (round, u): (f64, f64) = ((t / 6.0).floor(), t % 6.0);
    for (column, row) in cells() {
        let since: f64 = u - (0.4 + row * 1.35 + column * 0.09);
        if since < 0.0 {
            let is_next: bool = row == 0.0 || u > 0.15 + row * 1.35;
            out.at_cell(noise(column + row * 20.0, (t * 14.0).floor()), column, row, pick(is_next, 0.5, 0.18));
            continue;
        }
        let sign: char = if since < 0.12 { '█' } else { any_of(HEX, column + row * 12.0, round + 80.0) };
        out.at_cell(sign, column, row, if u > 4.4 && u < 5.0 && is_odd(u * 10.0) { 0.3 } else { ((6.0 - u) / 0.6).min(1.0) });
    }
}

/// Letters fall in twelve columns.
pub fn rain(out: &mut Signs<'_, '_>, t: f64) {
    for (column, row) in cells() {
        let fallen: f64 = (t * (3.0 + chance(column, 9.0) * 4.0) + chance(column, 2.0) * 8.0) % 6.0 - row;
        if (0.0..3.4).contains(&fallen) {
            let letter: char = any_of(CAPITALS, column * 7.0 + row, (t * 4.0 + chance(column, row) * 4.0).floor());
            out.at_cell(letter, column, row, pick(fallen < 1.0, 1.0, 0.6 - fallen * 0.14));
        }
    }
}

/// Two strands of 0 and 1 turn around each other.
pub fn helix(out: &mut Signs<'_, '_>, t: f64) {
    for at in upto(12) {
        let (height, near): (f64, f64) = (at * 0.62 + t * 3.0).sin_cos();
        let bit = |strand: f64| any_of(BITS, at + strand, (t * 3.0).floor() + at);
        out.put(bit(0.0), 4.0 + at * 6.0, 17.0 + height * 8.5, 0.62 + near * 0.38, SMALL);
        out.put(bit(30.0), 4.0 + at * 6.0, 17.0 - height * 8.5, 0.62 - near * 0.38, SMALL);
    }
}

/// A spark with a tail of signs runs around a track.
pub fn circuit(out: &mut Signs<'_, '_>, t: f64) {
    const TRACK: u8 = 26;
    let place = |at: f64| match at.rem_euclid(f64::from(TRACK)) {
        at if at < 12.0 => (at, 0.0),
        12.0 => (11.0, 1.0),
        at if at < 25.0 => (24.0 - at, 2.0),
        _ => (0.0, 1.0),
    };
    for (column, row) in upto(TRACK).map(place) {
        out.at_cell('·', column, row, 0.2);
    }
    let head: f64 = (t * 16.0).floor();
    for behind in upto(9) {
        let (column, row): (f64, f64) = place(head - behind);
        out.at_cell(if behind == 0.0 { '█' } else { noise(head - behind, 3.0) }, column, row, 1.0 - behind * 0.1);
    }
}

/// Five reels turn, each at its own speed.
pub fn slot_reels(out: &mut Signs<'_, '_>, t: f64) {
    for reel in upto(5) {
        let turned: f64 = t * (3.0 + chance(reel, 4.0) * 5.0);
        for row in upto(4).map(|row| row - 1.0) {
            let foot: f64 = 8.0 + (row + 1.0 - turned.fract()) * 11.0;
            out.put(noise(reel * 9.0, turned.floor() + row), 8.0 + reel * 14.0, foot, 1.0 - (foot - 19.0).abs() / 13.0, 12.0);
        }
    }
}

/// RUNNING, with letters that break and come back.
pub fn glitch(out: &mut Signs<'_, '_>, t: f64) {
    let now: f64 = (t * 11.0).floor();
    let is_shaken: bool = chance(1.0, (t * 5.0).floor()) > 0.6;
    for (at, letter) in letters("RUNNING") {
        let (is_broken, x): (bool, f64) = (chance(at, now) > 0.8, 6.0 + at * 10.0);
        let moved: f64 = if is_shaken { (chance(at, now) - 0.5) * 5.0 } else { 0.0 };
        out.put(if is_broken { noise(at, now) } else { letter }, x, 19.0 + moved, pick(is_broken, 0.55, 1.0), 13.0);
        if is_shaken {
            out.put(letter, x + moved, 19.0, 0.25, 13.0);
        }
    }
}

/// Signs are typed in one row, and taken back.
pub fn typing(out: &mut Signs<'_, '_>, t: f64) {
    let (round, u): (f64, f64) = ((t * 0.45).floor(), (t * 0.45).fract());
    let typed: f64 = if u < 0.6 { u / 0.6 } else { ((1.0 - u) / 0.25).min(1.0) };
    let count: f64 = (typed * 8.0).floor();
    for at in upto(count as u8) {
        out.put(noise(at, round + 9.0), 5.0 + at * 8.0, 19.0, 0.75, 13.0);
    }
    if (count < 8.0 && u < 0.6) || is_odd(t * 3.0) {
        out.put('█', 5.0 + count * 8.0, 19.0, 1.0, 13.0);
    }
}

/// Rings of signs run outwards from the middle.
pub fn ripple(out: &mut Signs<'_, '_>, t: f64) {
    for (column, row) in cells() {
        let wave: f64 = ((column - 5.5).hypot((row - 1.0) * 2.0) * 1.1 - t * 5.0).sin();
        let is_lit: bool = wave > 0.35;
        out.at_cell(if is_lit { noise(column + row * 20.0, (t * 9.0).floor()) } else { '·' }, column, row, pick(is_lit, wave, 0.18));
    }
}

/// Signs fall and stack up until the box is full.
pub fn stacking_up(out: &mut Signs<'_, '_>, t: f64) {
    const ALL: f64 = 36.0;
    let (round, u): (f64, f64) = ((t * 9.0 / 46.0).floor(), (t * 9.0) % 46.0);
    let lying: f64 = u.floor().min(ALL);
    let place = |at: f64| ((at * 7.0) % 12.0, 2.0 - (at / 12.0).floor());
    for at in upto(lying as u8) {
        let (column, row): (f64, f64) = place(at);
        out.at_cell(noise(at, round), column, row, if lying < ALL { 0.8 } else { pick(is_odd(t * 12.0), 1.0, 0.25) });
    }
    if lying < ALL {
        let (column, row): (f64, f64) = place(lying);
        out.put(noise(lying, (t * 20.0).floor()), 4.0 + column * 6.0, (8.0 + row * 8.0) * u.fract(), 1.0, SMALL);
    }
}

/// A wave of dots.
pub fn braille_wave(out: &mut Signs<'_, '_>, t: f64) {
    const FULLER: [char; 9] = ['⠀', '⢀', '⣀', '⣄', '⣤', '⣦', '⣶', '⣷', '⣿'];
    for at in upto(9) {
        let height: f64 = ((at * 0.8 - t * 5.0).sin() + (at * 0.37 + t * 2.3).sin() + 2.0) / 4.0;
        out.put(FULLER[((height * 9.0) as usize).min(8)], 5.0 + at * 8.0, 20.0, 0.45 + height * 0.55, 14.0);
    }
}

/// ACCESS, and GRANTED comes out from under blocks.
pub fn access_granted(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 5.0;
    out.word("ACCESS", 5.0, 9.0, 12.0, pick(u < 2.4, 0.5, 1.0), 12.0);
    for (at, letter) in letters("GRANTED") {
        let (since, x): (f64, f64) = (u - 1.4 - at * 0.13, 5.0 + at * 9.0);
        if since < 0.0 {
            out.put('█', x, 25.0, 0.3 + 0.25 * chance(at, (t * 14.0).floor()), 12.0);
        } else {
            let is_dim: bool = since < 0.12 || (u > 3.0 && u < 3.6 && is_odd(u * 10.0));
            out.put(letter, x, 25.0, pick(is_dim, 0.35, 1.0), 12.0);
        }
    }
}

/// A stream of signs breaks its way through a wall.
pub fn firewall_breach(out: &mut Signs<'_, '_>, t: f64) {
    let (now, deep): (f64, f64) = ((t * 14.0).floor(), ((t % 5.0) * 1.7).min(6.0));
    let is_through: bool = deep >= 6.0;
    for (column, row) in cells() {
        if row == 1.0 && column < 4.0 + deep {
            if is_through {
                let is_lit: bool = ((t * 12.0).floor() - column).rem_euclid(6.0) < 3.0;
                out.at_cell('>', column, row, pick(is_lit, 1.0, 0.3));
            } else if column >= 3.0 + deep {
                out.at_cell('>', column, row, 1.0);
            } else {
                out.at_cell(noise(column - now, 5.0), column, row, 0.45);
            }
        } else if (4.0..10.0).contains(&column) {
            let is_shaken: bool = (column - 4.0 - deep).abs() < 1.2 && row != 1.0 && chance(column + row, now) > 0.5;
            out.at_cell(if is_shaken { '▒' } else { '█' }, column, row, pick(is_through, 0.3, 0.7));
        }
    }
}

/// An alphabet slides along under another one.
pub fn cipher_wheel(out: &mut Signs<'_, '_>, t: f64) {
    let (slid, way): (f64, f64) = ((t * 2.2).floor(), (t * 2.2).fract());
    let letter = |at: f64| char::from(b'A' + at.rem_euclid(26.0) as u8);
    for at in upto(10).map(|at| at - 1.0) {
        out.put(letter(at + 30.0), 6.0 + at * 8.5, 9.0, pick(at == 4.0, 1.0, 0.4), 10.0);
        let x: f64 = 14.5 + (at - way) * 8.5;
        out.put(letter(at + slid + 7.0), x, 26.0, pick((x - 40.0).abs() < 4.5, 1.0, 0.4), 10.0);
    }
    out.put('│', 40.0, 17.5, 0.8, 8.0);
}

/// Addresses in memory scroll by.
pub fn address_log(out: &mut Signs<'_, '_>, t: f64) {
    let (line, way): (f64, f64) = ((t * 3.2).floor(), ((t * 3.2).fract() * 3.0).min(1.0));
    for row in upto(4) {
        let at: f64 = line + row - 3.0;
        let light: f64 = match row as u8 {
            0 => 0.35 * (1.0 - way),
            3 => way,
            _ => 0.25 + row * 0.2,
        };
        let address: usize = (chance(at, 3.0) * 1_048_575.0) as usize;
        let sign = |place: u8| match place {
            0 => '0',
            1 => 'x',
            2..=6 => char::from(HEX[address >> (4 * (6 - place)) & 15]),
            7 => ' ',
            _ if chance(at, 8.0) <= 0.7 => '·',
            8 => 'O',
            _ => 'K',
        };
        for place in 0..10 {
            out.put(sign(place), 4.0 + f64::from(place) * 6.6, 7.8 + (row - way) * 8.3, light, SMALL);
        }
    }
}

/// Eight bits count up.
pub fn binary_counter(out: &mut Signs<'_, '_>, t: f64) {
    let count: i64 = (t * 9.0) as i64;
    for at in 0..8 {
        let bit = |count: i64| count >> (7 - at) & 1 == 1;
        let (is_one, has_changed): (bool, bool) = (bit(count), bit(count) != bit(count - 1));
        out.put(if is_one { '1' } else { '0' }, 5.0 + f64::from(at) * 8.7, 19.0, if has_changed { 1.0 } else { pick(is_one, 0.75, 0.3) }, 13.0);
    }
}

/// Two sides send SYN and ACK to and fro, and agree.
pub fn handshake(out: &mut Signs<'_, '_>, t: f64) {
    let (step, way): (f64, f64) = ((t % 4.2 / 1.05).floor(), (t % 4.2 / 1.05).fract());
    let is_back: bool = is_odd(step);
    out.put('▌', 3.0, 19.0, pick(is_back, 0.4, 1.0), 13.0);
    out.put('▐', 69.0, 19.0, pick(is_back, 1.0, 0.4), 13.0);
    if step < 3.0 {
        let x: f64 = 15.0 + pick(is_back, 1.0 - way, way) * 42.0;
        out.word(if is_back { "ACK" } else { "SYN" }, x - 7.0, 7.0, 19.0, 1.0, 11.0);
        return;
    }
    out.word("OK", 32.0, 9.0, 19.0, 1.0, 13.0);
    for at in upto(3) {
        out.put('─', 11.0 + at * 6.0, 19.0, 0.6, 10.0);
        out.put('─', 51.0 + at * 6.0, 19.0, 0.6, 10.0);
    }
}

/// A row of stations lights up one by one.
pub fn hop_trace(out: &mut Signs<'_, '_>, t: f64) {
    let reached: f64 = (t * 5.0) % 14.0;
    for at in upto(11) {
        let (is_station, is_lit): (bool, bool) = (!is_odd(at), at <= reached);
        let sign: char = match (is_station, is_lit) {
            (true, true) => '●',
            (true, false) => '○',
            (false, _) => '─',
        };
        let light: f64 = if is_lit { pick(reached - at < 1.2, 1.0, 0.6) } else { 0.25 };
        out.put(sign, 5.0 + at * 6.2, 19.0, light, pick(is_station, 9.0, 10.0));
    }
}

/// Bars of a signal fill, then LINK.
pub fn uplink(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 4.0;
    for (at, bar) in letters("▂▃▄▅▆▇") {
        out.put(bar, 5.0 + at * 6.5, 20.0, pick(at < u * 3.2, 1.0, 0.18), 13.0);
    }
    if u > 2.0 {
        out.word("LINK", 47.0, 6.5, 19.0, pick(is_odd(u * 4.0) || u > 3.0, 1.0, 0.4), 10.0);
    } else {
        out.put(['|', '/', '-', '\\'][(t * 10.0) as usize % 4], 50.0, 19.0, 0.7, 11.0);
    }
}

/// How long the command has run: T+12.345, and T+02:07 from a minute on.
pub fn run_timer(out: &mut Signs<'_, '_>, _: f64) {
    let ran: f64 = out.command_ran_sec;
    out.put('T', 4.0, 19.0, 0.45, 12.0);
    out.put('+', 12.0, 19.0, 0.45, 12.0);
    let (large, small): (f64, f64) = if ran < 60.0 { (ran, ran.fract() * 1000.0) } else { (ran / 60.0, ran % 60.0) };
    let has_thousandths: bool = ran < 60.0;
    let mut signs = [digit(large, 10.0), digit(large, 1.0), if has_thousandths { '.' } else { ':' }, digit(small, 100.0), digit(small, 10.0), digit(small, 1.0)];
    if !has_thousandths {
        signs[3..].rotate_left(1);
        signs[5] = ' ';
    }
    for (at, sign) in signs.into_iter().enumerate() {
        out.put(sign, 22.0 + at as f64 * 8.6, 19.0, pick(at < 3, 1.0, 0.55), 13.0);
    }
}

/// A count from 05 to 01, then NEXT.
pub fn countdown(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 5.0;
    if u < 2.4 {
        let (left, light): (f64, f64) = (5.0 - (u / 0.5).floor(), 1.0 - (u % 0.5) * 1.1);
        out.word("CYCLE", 18.8, 8.6, 11.0, 0.5, 10.0);
        out.put('0', 31.0, 25.0, light, 14.0);
        out.put(digit(left, 1.0), 41.0, 25.0, light, 14.0);
        for at in upto(3).filter(|at| *at < left / 1.7) {
            out.put('▪', 6.0 + at * 6.0, 24.0, 0.5, SMALL);
            out.put('▪', 66.0 - at * 6.0, 24.0, 0.5, SMALL);
        }
        return;
    }
    let now: f64 = (t * 16.0).floor();
    for (at, letter) in letters("NEXT") {
        let is_scrambled: bool = u < 2.75 && chance(at, now) > 0.4;
        out.put(if is_scrambled { noise(at, now) } else { letter }, 24.45 + at * 7.7, 19.0, ((5.0 - u) / 0.4).min(1.0), 12.0);
    }
}

/// A packet slides in, sits in its place and is gone.
pub fn dead_drop(out: &mut Signs<'_, '_>, t: f64) {
    let (u, now): (f64, f64) = (t % 4.6, (t * 12.0).floor());
    let x: f64 = if u < 0.9 { -20.0 + (1.0 - (1.0 - u / 0.9).powi(3)) * 56.0 } else { 36.0 };
    if u < 3.3 {
        // Once it stands, its hooks open a little and close again.
        let open: f64 = if (0.9..1.25).contains(&u) { (1.0 - (u - 1.0).max(0.0) * 4.0) * 4.0 } else { 0.0 };
        out.put('[', x - 19.0 - open, 19.0, 1.0, 13.0);
        out.put(']', x + 19.0 + open, 19.0, 1.0, 13.0);
    }
    for at in upto(4) {
        let (gone, x): (f64, f64) = (2.4 + chance(at, 6.0) * 0.7, x - 10.5 + at * 7.0);
        if u < gone {
            out.put(noise(at, pick(u < 1.25, now, 9.0)), x, 19.0, pick(u < 1.25, 0.6, 1.0), 12.0);
        } else if u < gone + 0.25 {
            out.put('·', x, 19.0, 0.6, 12.0);
        }
    }
    if u > 3.3 {
        out.put('·', 36.0, 18.0, 1.0 - (u - 3.3), 13.0);
    }
}

/// Words are typed after a dim ghost of them.
pub fn ghost_typing(out: &mut Signs<'_, '_>, t: f64) {
    const WORDS: &str = "who's here";
    let u: f64 = t % 5.0;
    let (typed, ghost): (f64, f64) = ((u * 3.0 - 1.4).floor().clamp(0.0, 10.0), (u * 4.4).floor().min(10.0));
    for (at, letter) in letters(WORDS).take_while(|(at, _)| *at < ghost) {
        out.put(letter, 5.0 + at * 6.7, 18.0, pick(at < typed, 1.0, 0.35), 11.0);
    }
    if ghost < 10.0 {
        out.put('▏', 6.0 + ghost * 6.7, 18.0, 0.5, 12.0);
    }
    if typed < 10.0 || is_odd(t * 2.5) {
        out.put('█', (5.0 + typed * 6.7).min(69.0), 18.0, pick(typed < ghost, 0.9, 1.0), 11.0);
    }
}

/// Lanes of signs go out, and start again from a blank screen.
pub fn blackout(out: &mut Signs<'_, '_>, t: f64) {
    let (u, now, run): (f64, f64, f64) = (t % 5.2, (t * 12.0).floor(), (t * 10.0).floor());
    let is_dark: bool = (1.6..2.7).contains(&u);
    if is_dark {
        if is_odd(u * 4.0) {
            out.put('_', 4.0, 24.0, 0.9, 11.0);
        }
        return;
    }
    let is_starting: bool = (2.7..4.9).contains(&u);
    for (column, row) in cells().filter(|(column, row)| chance(column + run, row + 2.0) > 0.3) {
        let sign: char = noise(column + run, row + 9.0);
        let light: f64 = 0.2 + column * 0.07;
        if !is_starting {
            out.at_cell(sign, column, row, light * pick(u > 1.35 && u < 1.6, chance(row, now), 1.0));
            continue;
        }
        let reached: f64 = (u - 2.7 - row * 0.5) * 26.0;
        if column < reached {
            out.at_cell(if column > reached - 2.0 { '█' } else { sign }, column, row, light);
        }
    }
}

/// A PC of long ago counts its memory: 064 KB OK to 640 KB OK.
pub fn memory_count(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 25.0;
    let counted: f64 = ((u / 2.0).floor() + 1.0).min(10.0) * 64.0;
    let light: f64 = ((25.0 - u) * 2.0).min(1.0);
    for (at, tens) in [100.0, 10.0, 1.0].into_iter().enumerate() {
        out.put(digit(counted, tens), 5.0 + at as f64 * 7.7, 19.0, light, 12.0);
    }
    out.word("KB", 35.8, 7.7, 19.0, light * 0.6, 12.0);
    out.word("OK", 58.9, 7.7, 19.0, light, 12.0);
}

/// Scattered blocks are put together from the left.
pub fn disk_defrag(out: &mut Signs<'_, '_>, t: f64) {
    let (round, done): (f64, f64) = ((t * 7.0 / 44.0).floor(), ((t * 7.0) % 44.0).floor());
    for (column, row) in cells() {
        let at: f64 = column + row * 12.0;
        let (sign, light): (char, f64) = if at == done {
            ('▓', 1.0)
        } else if at < done && at < 24.0 {
            ('█', 0.85)
        } else if at > done && chance(at, round + 3.0) > 0.38 {
            ('▒', 0.55)
        } else {
            ('░', 0.25)
        };
        out.at_cell(sign, column, row, light);
    }
}

/// A modem dials, howls and connects.
pub fn modem(out: &mut Signs<'_, '_>, t: f64) {
    let (u, now): (f64, f64) = (t % 6.0, (t * 16.0).floor());
    if u < 1.6 {
        for (at, letter) in letters("ATDT 555").take_while(|(at, _)| *at < u * 6.0) {
            out.put(letter, 5.0 + at * 8.4, 19.0, 0.8, 12.0);
        }
    } else if u < 3.6 {
        for at in upto(12) {
            let loud: f64 = chance(at, now);
            let foot: f64 = 17.0 + (at * 1.3 + t * 22.0).sin() * (3.0 + loud * 6.0);
            out.put(if loud > 0.5 { '▪' } else { '·' }, 4.0 + at * 6.0, foot, 0.35 + loud * 0.6, SMALL);
        }
    } else {
        out.word("CONNECT", 8.0, 8.6, 12.0, 1.0, 12.0);
        for (at, digit) in letters("14400").take_while(|(at, _)| u - 3.8 > at * 0.1) {
            out.put(digit, 17.0 + at * 8.6, 25.0, 0.7, 12.0);
        }
    }
}

/// An old screen is turned on, says READY and is turned off.
pub fn crt_power_on(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 5.0;
    let mut beam = |half: f64| {
        for at in upto(12).filter(|at| (at - 5.5).abs() < half) {
            out.put('━', 4.0 + at * 6.0, 17.0, 1.0, 10.0);
        }
    };
    if u < 0.25 {
        out.put('·', 36.0, 17.0, 1.0, 16.0);
    } else if u < 0.6 {
        beam((u - 0.25) / 0.35 * 6.5);
    } else if u < 4.3 {
        let open: f64 = ((u - 0.6) / 0.25).min(1.0);
        for (row, words) in upto(3).zip(["STORVALD", "READY.", if is_odd(t * 3.0) { "█" } else { "" }]) {
            let is_lit: bool = (t * 14.0).floor() % 3.0 == row;
            out.word(words, 4.0, 6.0, 16.0 + (row - 1.0) * 8.0 * open, pick(is_lit, 1.0, 0.75), SMALL);
        }
    } else if u < 4.55 {
        beam((1.0 - (u - 4.3) * 4.0) * 6.5);
    } else if u < 4.75 {
        out.put('·', 36.0, 17.0, 1.0 - (u - 4.55) * 5.0, 16.0);
    }
}

/// A prompt of DOS, and words typed there.
pub fn dos_prompt(out: &mut Signs<'_, '_>, t: f64) {
    let words: &str = ["ver", "play", "win", "doom"][(t / 2.6) as usize % 4];
    let typed: f64 = ((t % 2.6 - 0.7) * 7.0).floor().clamp(0.0, words.len() as f64);
    out.word("C:\\>", 5.0, 7.7, 19.0, 0.6, 12.0);
    for (at, letter) in letters(words).take_while(|(at, _)| *at < typed) {
        out.put(letter, 35.8 + at * 7.7, 19.0, 1.0, 12.0);
    }
    if is_odd(t * 3.4) {
        out.put('_', 35.8 + typed * 7.7, 19.0, 1.0, 12.0);
    }
}

/// The head of drive A: looks for its place.
pub fn drive_seek(out: &mut Signs<'_, '_>, t: f64) {
    let (step, way): (f64, f64) = ((t * 3.4).floor(), ((t * 3.4).fract() * 3.0).min(1.0));
    let place = |step: f64| (chance(step, 1.0) * 8.0).floor();
    let head: f64 = place(step) + (place(step + 1.0) - place(step)) * way;
    out.put('A', 4.0, 19.0, pick(is_odd(t * 9.0), 1.0, 0.35), 12.0);
    out.put(':', 10.0, 19.0, 0.6, 12.0);
    for at in upto(8) {
        let is_there: bool = (at - head).abs() < 0.6;
        out.put(if is_there { '█' } else { '─' }, 20.0 + at * 6.6, 19.0, pick(is_there, 1.0, 0.3), 11.0);
    }
}

/// The Turbo button: 08 MHz to 16 MHz.
pub fn turbo_button(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 4.4;
    let is_on: bool = u > 1.2 && u < 4.0;
    let speed: f64 = if is_on {
        (8.0 + ((u - 1.2) * 22.0).floor()).min(16.0)
    } else if u >= 4.0 {
        (16.0 - ((u - 4.0) * 40.0).floor()).max(8.0)
    } else {
        8.0
    };
    out.put(digit(speed, 10.0), 9.0, 21.0, 1.0, 18.0);
    out.put(digit(speed, 1.0), 20.0, 21.0, 1.0, 18.0);
    out.word("MHz", 33.0, 5.6, 21.0, 0.5, SMALL);
    out.put(if is_on { '●' } else { '○' }, 60.0, 20.0, pick(is_on, 1.0, 0.35), 11.0);
}

/// LOADING, and the stripes of a tape run around it.
pub fn tape_loading(out: &mut Signs<'_, '_>, t: f64) {
    for (column, row) in cells() {
        if row == 1.0 && column > 0.0 && column < 11.0 {
            continue;
        }
        let is_lit: bool = (column * 0.9 + row * 2.1 - t * 9.0).rem_euclid(5.0) < 2.5;
        out.put(if is_lit { '█' } else { '░' }, 4.0 + column * 6.0, 6.5 + row * 10.0, pick(is_lit, 0.8, 0.2), SMALL);
    }
    out.word("LOADING.", 16.0, 6.0, 16.5, pick((t * 2.0).floor() % 4.0 == 3.0, 0.5, 1.0), SMALL);
}

/// A satellite flies in over a dish, and both are LINKED.
pub fn satellite_link(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 6.0;
    let way: f64 = (u / 2.4).min(1.0);
    let (x, foot): (f64, f64) = (72.0 - way * 58.0, 11.0 - (way * 1.57).sin() * 4.0);
    for at in upto(9) {
        out.put('·', 4.0 + at * 8.0 + (at % 2.0) * 3.0, at % 3.0 * 6.0 + 4.0, 0.22, 8.0);
    }
    out.put('◆', x, foot, 1.0, 10.0);
    out.put('━', x - 7.0, foot, 0.7, SMALL);
    out.put('━', x + 7.0, foot, 0.7, SMALL);
    out.put('◡', 14.0, 27.0, pick(u > 2.4, 1.0, 0.45), 13.0);
    if u >= 2.4 {
        for at in upto(3).filter(|at| *at < (u - 2.4) * 6.0) {
            let is_lit: bool = ((t * 10.0).floor() + at) % 3.0 == 0.0;
            out.put(':', 14.0, 13.0 + at * 4.0, pick(is_lit, 1.0, 0.4), SMALL);
        }
        for (at, letter) in letters("LINKED").take_while(|(at, _)| u - 3.0 > at * 0.07) {
            out.put(letter, 28.0 + at * 8.0, 20.0, 1.0, 12.0);
        }
    }
}

/// A craft flies along its course.
pub fn orbit_track(out: &mut Signs<'_, '_>, t: f64) {
    let (course, flown): (f64, f64) = ((t * 5.0 / 14.0).floor() * 1.1, (t * 5.0) % 14.0);
    for at in upto(12) {
        let (foot, behind): (f64, f64) = (17.0 - (at * 0.55 + course).sin() * 8.0, flown - at);
        if (0.0..1.0).contains(&behind) {
            out.put('◆', 4.0 + at * 6.0, foot, 1.0, 10.0);
        } else {
            out.put('·', 4.0 + at * 6.0, foot, pick((1.0..5.0).contains(&behind), 0.8 - behind * 0.13, 0.25), SMALL);
        }
    }
}

/// Two halves of a door open on ACCESS, and close.
pub fn blast_door(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 6.0;
    let open: f64 = ease(if u < 2.4 { ((u - 1.0) / 1.4).max(0.0) } else { (1.0 - (u - 4.6)).clamp(0.0, 1.0) });
    for (at, letter) in letters("ACCESS").filter(|(at, _)| open > 0.25 + (at - 2.5).abs() * 0.12) {
        out.put(letter, 14.5 + at * 8.6, 20.0, 1.0, 11.0);
    }
    for (row, at) in upto(3).flat_map(|row| upto(6).map(move |at| (row, at))) {
        let plate: char = if (at + row) % 3.0 == 0.0 { '▓' } else { '█' };
        let foot: f64 = 8.0 + row * 8.4;
        out.put(if at == 5.0 { '▐' } else { plate }, 4.0 + at * 6.0 - open * 32.0, foot, 0.75, 10.0);
        out.put(if at == 0.0 { '▌' } else { plate }, 40.0 + at * 6.0 + open * 32.0, foot, 0.75, 10.0);
    }
    if u < 1.0 && is_odd(u * 6.0) {
        out.put('●', 36.0, 5.0, 1.0, 6.0);
    }
}

/// A lift goes down: B01 to B12.
pub fn going_down(out: &mut Signs<'_, '_>, t: f64) {
    let (floor, way): (f64, f64) = ((t * 1.1).floor() % 12.0, ((t * 1.1).fract() * 3.0).min(1.0));
    let mut level = |floor: f64, foot: f64, light: f64| {
        for (at, sign) in ['B', digit(floor % 12.0 + 1.0, 10.0), digit(floor % 12.0 + 1.0, 1.0)].into_iter().enumerate() {
            out.put(sign, 10.0 + at as f64 * 10.0, foot, light, 16.0);
        }
    };
    level(floor, 20.0 + (1.0 - way) * 13.0, way);
    level(floor + 11.0, 20.0 - way * 13.0, 1.0 - way);
    for at in upto(4) {
        let is_lit: bool = at == (t * 3.0).floor() % 4.0;
        out.put('▼', 52.0, (at * 8.0 + t * 18.0) % 32.0 - 2.0, pick(is_lit, 0.85, 0.25), 8.0);
    }
    for at in upto(3) {
        out.put('│', 64.0, 8.0 + at * 9.0, 0.35, 10.0);
    }
}

/// A sight finds its target, and says LOCK.
pub fn target_lock(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 5.0;
    let away: f64 = 1.0 - (u / 2.2).min(1.0);
    let is_locked: bool = away == 0.0;
    for at in upto(16) {
        out.put('·', 6.0 + chance(at, 2.0) * 62.0, 6.0 + chance(at, 5.0) * 20.0, 0.25, SMALL);
    }
    out.put('▲', 36.0, 18.0, pick(is_locked, 1.0, 0.5), SMALL);
    let (x, foot, reach): (f64, f64, f64) = (36.0 + (u * 3.1).sin() * 24.0 * away, 17.0 + (u * 4.3).cos() * 7.0 * away, 9.0 + away * 7.0);
    let light: f64 = pick(is_locked && u < 3.2 && is_odd(u * 9.0), 0.3, 1.0);
    for (corner, side, down) in [('┌', -1.0, -4.0), ('┐', 1.0, -4.0), ('└', -1.0, 8.0), ('┘', 1.0, 8.0)] {
        out.put(corner, x + reach * side, foot + down, light, 10.0);
    }
    if is_locked && u > 3.2 {
        out.word("LO", 5.0, 7.0, 18.0, 1.0, 10.0);
        out.word("CK", 60.0, 7.0, 18.0, 1.0, 10.0);
    }
}

/// A map of the world, and places on it that answer.
pub fn world_pings(out: &mut Signs<'_, '_>, t: f64) {
    const LAND: [&[u8; 12]; 3] = [b".###..####..", b"..##.######.", b"...#..##..#."];
    for (column, row) in cells().filter(|(column, row)| LAND[*row as usize][*column as usize] == b'#') {
        out.put('▪', 4.0 + column * 6.0, 8.0 + row * 8.0, 0.32, 8.0);
    }
    let (newest, way): (f64, f64) = ((t * 1.4).floor(), (t * 1.4).fract());
    for before in upto(3) {
        let ping: f64 = newest - before;
        let place = |go: f64| ((chance(ping, go + 1.0) * 12.0).floor(), (chance(ping, go + 20.0) * 3.0).floor());
        // The first of fifteen places that is on land.
        let Some((column, row)) = upto(15).map(place).find(|(column, row)| LAND[*row as usize][*column as usize] == b'#') else { continue };
        let age: f64 = (before + way) / 3.0;
        out.put('◉', 4.0 + column * 6.0, 8.5 + row * 8.0, 1.0 - age, 8.0 + age * 2.0);
        if age < 0.35 {
            out.put('○', 4.0 + column * 6.0, 9.0 + row * 8.0, 1.0 - age * 3.0, 8.0 + age * 22.0);
        }
    }
}

/// A beam goes around, and what it finds stays lit for a while.
pub fn radar_sweep(out: &mut Signs<'_, '_>, t: f64) {
    for (column, row) in cells().filter(|(column, _)| *column < 11.0) {
        let (x, y): (f64, f64) = ((column - 5.0) * 6.0, (row - 1.0) * 8.4);
        let far: f64 = x.hypot(y * 1.6);
        if far > 33.0 {
            continue;
        }
        let since: f64 = (t * 2.6 - (y * 1.6).atan2(x)).rem_euclid(std::f64::consts::TAU);
        let is_found: bool = chance(column + row * 11.0, 3.0) > 0.93 && far > 5.0;
        if far < 2.0 {
            out.put('+', 36.0 + x, 16.5 + y, 1.0, SMALL);
        } else if is_found {
            out.put('◆', 36.0 + x, 16.5 + y, (1.0 - since / 5.0).max(0.15), 10.0);
        } else {
            out.put('·', 36.0 + x, 16.5 + y, (1.0 - since / 1.6).max(0.15), SMALL);
        }
    }
}

/// A voice is compared with one on tape: MATCH, 99 %.
pub fn voice_match(out: &mut Signs<'_, '_>, t: f64) {
    const TALLER: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let (u, now): (f64, f64) = (t % 5.0, (t * 9.0).floor());
    if u < 2.8 {
        for at in upto(11) {
            let is_heard: bool = at / 11.0 < u / 2.6;
            let tall: f64 = if is_heard { 2.0 + chance(at, 9.0) * 6.0 } else { (at * 1.7 + now * 0.9).sin().abs() * chance(at, now) * 6.0 };
            out.put(TALLER[(tall as usize).min(7)], 6.0 + at * 6.0, 21.0, pick(is_heard, 1.0, 0.35), 12.0);
        }
        return;
    }
    let sure: f64 = ((u - 2.8) * 140.0).floor().min(99.0);
    out.word("MATCH", 6.0, 7.6, 19.0, 1.0, 12.0);
    out.put(if sure < 10.0 { ' ' } else { digit(sure, 10.0) }, 50.0, 19.0, 0.7, 12.0);
    out.put(digit(sure, 1.0), 58.0, 19.0, 0.7, 12.0);
    out.put('%', 66.0, 19.0, 0.7, 10.0);
}

/// A card is drawn through its slot: CLEARED.
pub fn keycard(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 4.6;
    for at in upto(9) {
        out.put('━', 5.0 + at * 6.0, 24.0, 0.4, SMALL);
    }
    if u < 1.6 {
        let x: f64 = if u < 0.7 { -14.0 + u * 20.0 } else { (u - 0.7) * 66.0 };
        for (part, right) in [('▐', 4.0), ('█', 10.0), ('▌', 17.0)] {
            out.put(part, x + right, 16.0, 1.0, 14.0);
        }
    }
    for (at, letter) in letters("CLEARED").take_while(|(at, _)| u - 1.7 > at * 0.05) {
        out.put(letter, 5.0 + at * 7.4, 14.0, 1.0, 11.0);
    }
    let is_open: bool = u > 1.6;
    out.put(if is_open { '●' } else { '○' }, 65.0, 15.0, pick(is_open && u < 2.4 && is_odd(u * 9.0), 0.3, 1.0), 11.0);
}

/// Two keys turn at the same moment: CONFIRMED.
pub fn two_keys(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 6.0;
    if u >= 3.2 {
        for (at, letter) in letters("CONFIRMED").take_while(|(at, _)| u - 3.2 > at * 0.04) {
            out.put(letter, 5.0 + at * 7.7, 19.0, pick(u < 3.9 && is_odd(u * 9.0), 0.4, 1.0), 12.0);
        }
        return;
    }
    let turned: usize = ((u - 1.0).max(0.0) * 4.0) as usize;
    for x in [7.0, 49.0] {
        out.put('(', x, 20.0, 0.6, 15.0);
        out.put(')', x + 16.0, 20.0, 0.6, 15.0);
        out.put(['│', '╱', '─'][turned.min(2)], x + 8.0, 19.0, 1.0, 11.0);
    }
    if u < 1.0 {
        out.put(digit(3.0 - (u * 3.0).floor(), 1.0), 36.0, 20.0, 0.7, 12.0);
    } else {
        out.put(if turned >= 2 { '●' } else { '○' }, 36.0, 19.0, 1.0, 10.0);
    }
}

/// Two rows of numbers are read out, one by one.
pub fn numbers_station(out: &mut Signs<'_, '_>, t: f64) {
    let read: f64 = (t * 3.2).floor();
    let (round, last): (f64, f64) = ((read / 12.0).floor(), read % 12.0);
    for at in upto(10) {
        let (x, foot): (f64, f64) = (9.0 + at % 5.0 * 13.5, 12.0 + (at / 5.0).floor() * 13.0);
        if at <= last {
            out.put(digit(chance(at + round * 10.0, 7.0) * 10.0, 1.0), x, foot, pick(at == last, 1.0, 0.5), 13.0);
        } else {
            out.put('·', x, foot, 0.2, 13.0);
        }
    }
}

/// Our name in Morse, a letter at a time.
pub fn morse(out: &mut Signs<'_, '_>, t: f64) {
    const NAME: [(char, &str); 8] = [('S', "..."), ('T', "-"), ('O', "---"), ('R', ".-."), ('V', "...-"), ('A', ".-"), ('L', ".-.."), ('D', "-..")];
    let (now, way): (usize, f64) = ((t * 1.15) as usize % 9, (t * 1.15).fract());
    if let Some((letter, code)) = NAME.get(now) {
        for (at, sign) in letters(code).take_while(|(at, _)| way * 1.5 > at / code.len() as f64) {
            let is_short: bool = sign == '.';
            out.put(if is_short { '●' } else { '━' }, 37.0 + at * 9.0, 15.0, 1.0, pick(is_short, 7.0, 11.0));
        }
        out.put(*letter, 14.0, 17.0, pick(way > 0.7, 1.0, 0.15), 14.0);
    }
    for (at, (letter, _)) in NAME.iter().enumerate() {
        let is_sent: bool = at < now || (at == now && way > 0.7);
        out.put(if is_sent { *letter } else { '·' }, 5.0 + at as f64 * 8.6, 26.0, if is_sent { pick(at == now, 1.0, 0.6) } else { 0.2 }, SMALL);
    }
}

/// A film runs by, slower and slower, and stops at FRAME 07.
pub fn microfilm(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 6.0;
    let way: f64 = (u / 3.0).min(1.0);
    let left: f64 = (1.0 - way).powi(3) * 420.0;
    for at in upto(11).map(|at| at - 1.0) {
        let x: f64 = at * 8.0 + 8.0 - left % 8.0;
        out.put('▪', x, 6.0, 0.45, 6.0);
        out.put('▪', x, 28.0, 0.45, 6.0);
    }
    if way == 1.0 {
        for (at, letter) in letters("FRAME 07").filter(|(_, letter)| *letter != ' ') {
            out.put(if u < 3.25 { noise(at, (t * 14.0).floor()) } else { letter }, 9.0 + at * 7.7, 19.0, ((6.0 - u) * 2.5).min(1.0), 12.0);
        }
        return;
    }
    for frame in upto(4).map(|frame| frame - 1.0) {
        let x: f64 = frame * 62.0 - 13.0 + left % 62.0;
        for at in upto(7) {
            out.put(noise(at + frame * 9.0, (left / 62.0).floor() * 3.0 + frame), x + at * 7.4, 19.0, 0.15 + 0.45 * way, 11.0);
        }
        out.put('│', x - 6.0, 18.0, 0.4, 13.0);
    }
}

/// A dot finds its way between four beams that swing.
pub fn laser_hallway(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 6.0;
    let walked: f64 = (u / 5.0).min(1.0) * 4.0;
    let x: f64 = 4.0 + (walked.floor() + ((walked.fract() - 0.55) / 0.45).max(0.0)) * 16.0;
    for beam in upto(4) {
        let middle: f64 = 12.0 + beam * 16.0 + (t * 2.4 + beam * 2.0).sin() * 3.0;
        let (sign, lean): (char, f64) = if is_odd(beam) { ('╲', 3.5) } else { ('╱', -3.5) };
        let is_near: bool = x > middle - 7.0 && x < middle + 5.0;
        for row in upto(3) {
            out.put(sign, middle + lean * (row - 1.0), 8.0 + row * 8.4, pick(is_near, 0.1, 0.75), 10.0);
        }
    }
    out.put('●', x.min(68.0), 19.0, pick(u > 5.2 && !is_odd(u * 8.0), 0.2, 1.0), 8.0);
}

/// Two lines, and a voice on one of them.
pub fn wiretap(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 6.0;
    let is_on: bool = u > 1.4 && u < 5.2;
    for at in upto(10) {
        let x: f64 = 4.0 + at * 5.6;
        out.put('─', x, 9.0, 0.35, 10.0);
        let swing: f64 = if is_on { (at * 1.1 - t * 13.0).sin() * (t * 3.1 + at * 0.3).sin().abs() * 5.0 } else { 0.0 };
        let is_loud: bool = swing.abs() > 1.2;
        out.put(if is_loud { '▪' } else { '─' }, x, 22.0 + swing, pick(is_on, 1.0, 0.35), pick(is_loud, 8.0, 10.0));
    }
    out.put('A', 66.0, 9.5, 0.4, SMALL);
    out.put('B', 66.0, 22.5, pick(is_on, 1.0, 0.4), SMALL);
}

/// READ ONCE THEN GONE burns from the right, and sparks rise.
pub fn burn_after_reading(out: &mut Signs<'_, '_>, t: f64) {
    let (u, now): (f64, f64) = (t % 6.0, (t * 14.0).floor());
    let fire: f64 = 90.0 - (u - 1.8).max(0.0) * 30.0;
    for (row, words) in upto(2).zip(["READ ONCE", "THEN GONE"]) {
        for (at, letter) in letters(words).filter(|(_, letter)| *letter != ' ') {
            let (x, foot): (f64, f64) = (5.0 + at * 7.7, 12.0 + row * 13.0);
            let left: f64 = fire + (row * 3.0 + at).sin() * 4.0 - x;
            if left > 8.0 {
                out.put(letter, x, foot, (u * 3.0).min(1.0), 12.0);
            } else if left > 0.0 {
                out.put(if chance(at + row * 9.0, now) > 0.4 { '▒' } else { '*' }, x, foot, 0.4 + chance(at, now) * 0.6, 11.0);
            }
        }
    }
    if u > 1.8 && fire > -14.0 {
        for spark in upto(9) {
            let flown: f64 = t * 1.3 + chance(spark, 3.0);
            out.put('·', fire + 4.0 + chance(spark, flown.floor()) * 14.0, 24.0 - flown.fract() * 22.0, (1.0 - flown.fract()) * 0.8, 10.0);
        }
    }
}

/// A submarine sends a ping, and it comes back.
pub fn submarine_ping(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 5.0;
    out.put('▂', 5.0, 20.0, 0.8, 10.0);
    out.put('█', 10.0, 20.0, 0.9, 8.0);
    out.put('▂', 15.0, 20.0, 0.8, 10.0);
    for at in upto(9) {
        out.put('·', 4.0 + at * 8.0, 27.0, 0.2, SMALL);
    }
    for ring in upto(3).filter(|_| u < 2.0) {
        let x: f64 = 20.0 + u * 24.0 - ring * 6.0;
        if x > 19.0 && x < 66.0 {
            out.put(')', x, 19.0, (1.0 - ring * 0.3) * (1.0 - u * 0.25), (12.0 + x / 16.0).round());
        }
    }
    out.put('◆', 66.0, 19.0, pick(u > 1.85 && u < 3.4, 1.0 - (u - 1.85) * 0.55, 0.08), 10.0);
    for ring in upto(2).filter(|_| u > 2.1 && u < 3.9) {
        let x: f64 = 60.0 - (u - 2.1) * 24.0 + ring * 6.0;
        if x > 20.0 && x < 61.0 {
            out.put('(', x, 19.0, 0.5 - ring * 0.2, 10.0);
        }
    }
    if u > 3.9 {
        out.put('▪', 10.0, 11.0, pick(is_odd(u * 7.0), 1.0, 0.1), 7.0);
    }
}

/// Windows of a town at night light up, one here, one there.
pub fn safe_house(out: &mut Signs<'_, '_>, t: f64) {
    const FLOORS: [u8; 12] = [2, 3, 3, 1, 2, 2, 3, 3, 2, 1, 3, 3];
    const LIT_IN_ORDER: [usize; 14] = [5, 14, 1, 18, 9, 22, 3, 12, 20, 7, 16, 0, 24, 10];
    let u: f64 = t % 7.0;
    let lit: f64 = if u < 4.6 { u * 3.0 } else { 99.0 };
    let windows = FLOORS.iter().enumerate().flat_map(|(house, floors)| upto(*floors).map(move |floor| (house as f64, floor)));
    for (at, (house, floor)) in windows.enumerate() {
        let place: Option<f64> = LIT_IN_ORDER.iter().position(|window| *window == at).map(|place| place as f64).filter(|place| *place < lit && u < 6.3);
        let light: f64 = place.map_or(0.28, |place| pick(lit - place < 0.5, 0.5, 1.0));
        out.put(if place.is_some() { '■' } else { '▫' }, 4.0 + house * 6.0, 24.0 - floor * 8.0, light, 8.0);
    }
    if u > 5.0 && u < 5.8 && is_odd(u * 8.0) {
        out.put('·', 36.0, 4.0, 1.0, 8.0);
    }
}

/// A telephone rings: LINE OPEN.
pub fn red_phone(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 8.0;
    let does_ring: bool = u < 0.8 || (u > 1.3 && u < 2.1);
    let shaken: f64 = if does_ring { pick(is_odd(t * 24.0), 1.0, -1.0) } else { 0.0 };
    out.word("▄▄▄▄▄", 9.0 + shaken, 6.0, 8.0, 1.0, 10.0);
    out.put('█', 8.0 + shaken, 13.0, 1.0, 8.0);
    out.put('█', 34.0 + shaken, 13.0, 1.0, 8.0);
    out.word("▗▟█▙▖", 9.0, 6.0, 25.0, 1.0, 10.0);
    if does_ring {
        out.put('(', 2.0, 12.0, 0.9, 11.0);
        out.put(')', 41.0, 12.0, 0.9, 11.0);
    }
    if u > 2.2 {
        out.word("LINE", 47.0, 6.4, 12.0, 0.55, 10.0);
        out.word("OPEN", 47.0, 6.4, 24.0, 1.0, 10.0);
    }
}

/// The greetings of a demo scroll by on a wave.
pub fn sine_scroller(out: &mut Signs<'_, '_>, t: f64) {
    const WORDS: &[u8] = b"STORVALD PRESENTS ... GREETINGS TO THE DUCK, THE GOOSE AND YOU ...   ";
    let (gone, way): (usize, f64) = ((t * 4.2) as usize, (t * 4.2).fract());
    for at in 0..11 {
        let x: f64 = (at as f64 - way) * 8.0 + 4.0;
        let light: f64 = (x / 9.0).min((74.0 - x) / 9.0).min(1.0);
        out.put(char::from(WORDS[(at + gone) % WORDS.len()]), x, 18.0 + (x * 0.09 + t * 4.0).sin() * 6.0, light, 12.0);
    }
}

/// Three bars of copper go up and down, one behind the other.
pub fn raster_bars(out: &mut Signs<'_, '_>, t: f64) {
    for bar in upto(3) {
        let (height, near): (f64, f64) = (t * 1.9 + bar * 0.95).sin_cos();
        for (line, light) in [(-2.0, 0.18), (-1.0, 0.5), (0.0, 1.0), (1.0, 0.5), (2.0, 0.18)] {
            out.line(18.0 + height * 10.0 + line * 2.1, light * pick(near > 0.0, 1.0, 0.55));
        }
    }
}

/// Stars fly at the reader.
pub fn starfield(out: &mut Signs<'_, '_>, t: f64) {
    for star in upto(26) {
        let flown: f64 = t * 0.55 + chance(star, 1.0);
        let (far, round): (f64, f64) = (1.0 - flown.fract(), flown.floor());
        let x: f64 = 36.0 + (chance(star, round + 3.0) - 0.5) * 26.0 / (far + 0.05);
        let foot: f64 = 16.0 + (chance(star, round + 9.0) - 0.5) * 13.0 / (far + 0.05);
        if x > 0.0 && x < 72.0 && foot > 2.0 && foot < 30.0 {
            let (sign, size): (char, f64) = if far < 0.3 { ('●', 5.0) } else { (if far < 0.6 { '•' } else { '·' }, 9.0) };
            out.put(sign, x, foot, 1.05 - far, size);
        }
    }
}

/// Clouds of light and dark blocks.
pub fn plasma(out: &mut Signs<'_, '_>, t: f64) {
    for (column, row) in cells() {
        let wave: f64 = (column * 0.55 + t * 2.0).sin() + (row * 1.3 - t * 1.7).sin() + ((column + row * 2.0) * 0.4 + t * 1.1).sin();
        out.put([' ', '░', '▒', '▓', '█'][(((wave + 2.4) * 1.05).max(0.0) as usize).min(4)], 4.0 + column * 6.0, 8.5 + row * 8.6, 0.85, 10.0);
    }
}

/// The notes of a song scroll by, the one that plays in the middle.
pub fn music_tracker(out: &mut Signs<'_, '_>, t: f64) {
    const NOTES: [&str; 8] = ["C-4", "---", "E-4", "G-4", "---", "A-3", "---", "C-5"];
    const EFFECTS: [&str; 8] = ["01", "..", "04", "..", "01", "..", "07", ".."];
    for row in 0..3 {
        // Line 63 of the pattern is over line 0.
        let line: usize = (t * 6.0) as usize + 63 + row;
        let (foot, light): (f64, f64) = (8.3 + row as f64 * 8.3, if row == 1 { 1.0 } else { 0.32 });
        let (number, step): (f64, usize) = ((line % 64) as f64, line % 8);
        out.put(digit(number, 10.0), 4.0, foot, light, 8.5);
        out.put(digit(number, 1.0), 9.6, foot, light, 8.5);
        for (words, x) in [(NOTES[step], 20.8), (EFFECTS[step * 3 % 8], 43.2), (EFFECTS[step], 60.0)] {
            out.word(words, x, 5.6, foot, light, 8.5);
        }
    }
}

/// A maze grows, a wall at a time.
pub fn endless_maze(out: &mut Signs<'_, '_>, t: f64) {
    let grown: f64 = (t * 16.0).floor();
    let (top, last): (f64, f64) = ((grown / 12.0).floor() - 2.0, grown % 12.0);
    for (column, row) in cells().filter(|(column, row)| *row < 2.0 || *column <= last) {
        let wall: char = if chance(top + row, column + 2.0) > 0.5 { '╱' } else { '╲' };
        out.put(wall, 4.0 + column * 6.0, 9.0 + row * 8.6, pick(row == 2.0 && column == last, 1.0, 0.75), 11.0);
    }
}

/// A home computer of long ago loads from its disk.
pub fn load_from_disk(out: &mut Signs<'_, '_>, t: f64) {
    let u: f64 = t % 7.0;
    let mut line = |words: &str, foot: f64, light: f64| out.word(words, 5.0, 7.6, foot, light, 11.5);
    if u < 2.2 {
        const TYPED: &str = "LOAD\"*\",8";
        line(&TYPED[..((u * 7.0) as usize).min(TYPED.len())], 18.0, 1.0);
    } else if u < 3.6 {
        line("SEARCHING", 12.0, 0.6);
        line("FOR BOSS", 25.0, 1.0);
    } else if u < 5.0 {
        line("SEARCHING", 12.0, 0.35);
        line("LOADING", 25.0, 1.0);
    } else {
        line("READY.", 12.0, 1.0);
        line(if is_odd(u * 3.0) { "█" } else { "" }, 25.0, 1.0);
    }
}

/// A cube of dots turns.
pub fn wire_cube(out: &mut Signs<'_, '_>, t: f64) {
    let ((sin_a, cos_a), (sin_b, cos_b)): ((f64, f64), (f64, f64)) = ((t * 1.1).sin_cos(), (t * 0.8).sin_cos());
    let corner = |at: usize| -> (f64, f64, f64) {
        let [x, y, z]: [f64; 3] = [1, 2, 4].map(|bit| if at & bit == 0 { -1.0 } else { 1.0 });
        let (x, z): (f64, f64) = (x * cos_a - z * sin_a, x * sin_a + z * cos_a);
        let (y, z): (f64, f64) = (y * cos_b - z * sin_b, y * sin_b + z * cos_b);
        let near: f64 = 22.0 / (z + 4.2);
        (36.0 + x * near * 1.5, 17.5 + y * near * 1.02, z)
    };
    for (from, bit) in (0..8).flat_map(|from| [1, 2, 4].map(|bit| (from, bit))).filter(|(from, bit)| from & bit == 0) {
        let (one, other): ((f64, f64, f64), (f64, f64, f64)) = (corner(from), corner(from | bit));
        for way in upto(7).map(|step| step / 6.0) {
            let between = |one: f64, other: f64| one + (other - one) * way;
            out.put('·', between(one.0, other.0), between(one.1, other.1), 0.75 - between(one.2, other.2) * 0.25, 11.0);
        }
    }
}

/// Three meters jump to a beat, each with its peak.
pub fn level_meters(out: &mut Signs<'_, '_>, t: f64) {
    for row in upto(3) {
        let beats: f64 = t * (2.0 + row * 0.5);
        let (beat, way): (f64, f64) = (beats.floor(), beats.fract());
        let level: f64 = (-way * (2.2 - row * 0.3)).exp() * (0.65 + chance(beat, row) * 0.35) * 11.0;
        let peak: f64 = ((-way * 0.7).exp() * (0.7 + chance(beat, row) * 0.3)).min(1.0) * 11.0;
        for at in upto(11) {
            let is_lit: bool = at < level;
            out.put(if is_lit { '▮' } else { '▯' }, 5.0 + at * 6.2, 8.6 + row * 8.4, pick(is_lit, 0.55 + at * 0.045, 0.16), SMALL);
        }
        out.put('▮', 5.0 + peak.floor().min(10.0) * 6.2, 8.6 + row * 8.4, 1.0, SMALL);
    }
}

/// A ribbon with four sides twists.
pub fn twister(out: &mut Signs<'_, '_>, t: f64) {
    for column in upto(18) {
        let turned: f64 = t * 2.2 + (t * 1.3 + column * 0.16).sin() * 1.6;
        for (side, light) in upto(4).zip([0.95, 0.4, 0.7, 0.2]) {
            let edge = |side: f64| (turned + side * std::f64::consts::FRAC_PI_2).sin() * 10.0;
            let (top, end): (f64, f64) = (edge(side), edge(side + 1.0));
            if end > top {
                out.bar(column * 4.0, 14.5 + top, 4.0, end - top, light);
            }
        }
    }
}
