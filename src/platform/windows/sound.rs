//! The sounds: the chime that ends a countdown, the beeps that ring until they are stopped, and the
//! test of both. Each sound has its own thread and plays on the owner's sound channel.
//! A sound is a stream of short blocks, so its level can change while it plays and it stops without a click.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows_sys::Win32::Media::Audio::*;

use super::util::from_wide;
use crate::consts::{CHIME_MS, SOUND_DEVICE, TEST_BEEPS_MS};

const RATE: u32 = 48_000;
const PEAK: f64 = 0.95;
/// Pitch in Hz, start in s and decay time in s of the two notes.
const NOTES: [(f64, f64, f64); 2] = [(784.0, 0.0, 0.2), (1046.5, 0.16, 0.5)];
/// Share of each overtone of a note, from the second one.
const OVERTONES: [f64; 2] = [0.4, 0.2];
const NOTE_ATTACK_S: f64 = 0.01;
/// How hard the sum of the notes is pushed into a soft limit, which makes the chime fuller at the same peak.
const CHIME_DRIVE: f64 = 1.5;
const CHIME_TAPER_S: f64 = 0.06;
const BEEP_HZ: f64 = 2000.0;
/// The beeps' odd overtones, softening the square wave.
const BEEP_PARTS: [f64; 4] = [1.0, 3.0, 5.0, 7.0];
const BEEP_COUNT: usize = 4;
const BEEP_STEP_S: f64 = 0.125;
const BEEP_LEN_S: f64 = 0.08;
const BEEP_RAMP_S: f64 = 0.004;
const BEEP_CYCLE_S: f64 = 1.0;
/// One block of the stream, 15 ms. A level change is heard after the queued blocks, so they are few;
/// with 3 of them (45 ms) the output runs dry and the sound is torn.
const BLOCK: usize = 720;
const QUEUED: usize = 8;
const POLL: Duration = Duration::from_millis(5);
/// An output that finishes no block this long is given up.
const STALL: Duration = Duration::from_secs(2);
/// How long the alarm waits before it looks for its output again.
const RETRY: Duration = Duration::from_secs(1);
const RETRY_STEP: Duration = Duration::from_millis(20);
const STACK: usize = 128 * 1024;

fn seconds(n: usize) -> f64 {
    n as f64 / f64::from(RATE)
}

fn to_samples(v: &[f64]) -> Vec<i16> {
    let top = v.iter().fold(0.0_f64, |m, x| m.max(x.abs())).max(1e-9);
    v.iter().map(|x| (x / top * PEAK * f64::from(i16::MAX)).round() as i16).collect()
}

/// The chime at full level, mono, 48 kHz, 16 bit: two notes with overtones, the second one 160 ms
/// after the first, fading out to silence at `CHIME_MS`.
pub fn chime_samples() -> Vec<i16> {
    let total = (f64::from(RATE) * CHIME_MS as f64 / 1000.0).round() as usize;
    let end = seconds(total);
    let v: Vec<f64> = (0..total)
        .map(|i| {
            let t = seconds(i);
            let notes: f64 = NOTES.iter().map(|&(hz, start, decay)| note(t - start, hz, decay)).sum();
            let left = ((end - t) / CHIME_TAPER_S).min(1.0);
            notes * (std::f64::consts::FRAC_PI_2 * left).sin()
        })
        .collect();
    let top = v.iter().fold(0.0_f64, |m, x| m.max(x.abs())).max(1e-9);
    let limited: Vec<f64> = v.iter().map(|x| (CHIME_DRIVE * x / top).tanh()).collect();
    to_samples(&limited)
}

/// One note at `t` seconds from its start.
fn note(t: f64, hz: f64, decay: f64) -> f64 {
    if t < 0.0 {
        return 0.0;
    }
    let attack = (t / NOTE_ATTACK_S).min(1.0);
    let wave = |k: f64| (std::f64::consts::TAU * hz * k * t).sin();
    let tone = wave(1.0) + OVERTONES[0] * wave(2.0) + OVERTONES[1] * wave(3.0);
    attack * (-t / decay).exp() * tone
}

/// One second of the beeps at full level: four short ones, then silence, so it can be repeated.
pub fn beep_cycle() -> Vec<i16> {
    let total = (f64::from(RATE) * BEEP_CYCLE_S).round() as usize;
    let v: Vec<f64> = (0..total)
        .map(|i| {
            let t = seconds(i);
            (0..BEEP_COUNT).map(|k| beep(t - k as f64 * BEEP_STEP_S)).sum()
        })
        .collect();
    to_samples(&v)
}

/// One beep at `t` seconds from its start.
fn beep(t: f64) -> f64 {
    if !(0.0..BEEP_LEN_S).contains(&t) {
        return 0.0;
    }
    let ramp = (t / BEEP_RAMP_S).min((BEEP_LEN_S - t) / BEEP_RAMP_S).min(1.0);
    let wave: f64 = BEEP_PARTS.iter().map(|k| (std::f64::consts::TAU * BEEP_HZ * k * t).sin() / k).sum();
    ramp * wave
}

/// Hands out the samples block by block, moving the level in a straight line inside each block.
#[derive(Clone)]
struct Player {
    samples: Arc<Vec<i16>>,
    pos: usize,
    looping: bool,
    /// Samples that may be given out at most, if limited.
    limit: Option<usize>,
    given: usize,
    gain: f32,
}

impl Player {
    fn new(samples: &Arc<Vec<i16>>, looping: bool, limit: Option<usize>, gain: f32) -> Player {
        Player { samples: Arc::clone(samples), pos: 0, looping, limit, given: 0, gain }
    }

    fn next(&mut self) -> Option<i16> {
        if self.limit.is_some_and(|l| self.given >= l) {
            return None;
        }
        if self.pos >= self.samples.len() {
            if !self.looping || self.samples.is_empty() {
                return None;
            }
            self.pos = 0;
        }
        self.pos += 1;
        self.given += 1;
        Some(self.samples[self.pos - 1])
    }

    /// Fills `out`, ending at the `target` level. False once the sound has nothing left to give.
    fn fill(&mut self, out: &mut [i16], target: f32) -> bool {
        let step = (target - self.gain) / out.len() as f32;
        let mut more = true;
        for (k, o) in out.iter_mut().enumerate() {
            match self.next() {
                Some(v) => *o = (f32::from(v) * (self.gain + step * (k + 1) as f32)).round() as i16,
                None => (*o, more) = (0, false),
            }
        }
        self.gain = target;
        more
    }
}

/// The number of the output whose name starts with `name`. Looked up before every sound:
/// the numbers change when a device is plugged in.
fn find_output(name: &str) -> Option<u32> {
    // SAFETY: plain query.
    let count = unsafe { waveOutGetNumDevs() };
    (0..count).find(|&i| {
        // SAFETY: `caps` is plain data and its size is passed along.
        let caps = unsafe {
            let mut caps: WAVEOUTCAPSW = std::mem::zeroed();
            if waveOutGetDevCapsW(i as usize, &mut caps, size_of::<WAVEOUTCAPSW>() as u32) != 0 {
                return false;
            }
            caps
        };
        let wide = caps.szPname;
        from_wide(&wide).starts_with(name)
    })
}

/// A block of the stream; the header points into the same allocation.
#[repr(C)]
struct Block {
    header: WAVEHDR,
    data: [i16; BLOCK],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Played {
    /// The sound ended or was stopped.
    Done,
    /// The output did not take the sound, or never played the first block of it.
    Refused,
    /// The output took it, then stalled or failed.
    Lost,
}

/// What one sound plays and when it stops.
struct Voice {
    player: Player,
    /// Level in percent, changed from outside while it plays.
    level: Arc<AtomicU32>,
    turn: Arc<AtomicU32>,
    mine: u32,
}

impl Voice {
    fn stopped(&self) -> bool {
        self.turn.load(Ordering::Relaxed) != self.mine
    }

    fn target(&self) -> f32 {
        self.level.load(Ordering::Relaxed).min(100) as f32 / 100.0
    }
}

/// Plays the voice on one output until it ends or is stopped; the output is open only meanwhile.
fn stream(device: u32, v: &mut Voice) -> Played {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let size = size_of::<WAVEHDR>() as u32;
    let mut out: HWAVEOUT = std::ptr::null_mut();
    // SAFETY: `out` is a valid place for the handle; the format outlives the call.
    if unsafe { waveOutOpen(&mut out, device, &format, 0, 0, CALLBACK_NULL) } != 0 {
        return Played::Refused;
    }
    let mut blocks: Vec<Box<Block>> = (0..QUEUED)
        .map(|_| {
            // SAFETY: both fields are plain data, for which all zeros is a valid value.
            let mut b: Box<Block> = Box::new(unsafe { std::mem::zeroed() });
            b.header.lpData = b.data.as_mut_ptr().cast();
            b.header.dwBufferLength = size_of_val(&b.data) as u32;
            b
        })
        .collect();
    // SAFETY: the blocks are boxed, so they stay in place until the output is reset and they are
    // unprepared below, before they are dropped.
    let prepared = blocks.iter_mut().all(|b| unsafe { waveOutPrepareHeader(out, &mut b.header, size) } == 0);
    let played = if prepared { run(out, &mut blocks, v) } else { Played::Refused };
    // SAFETY: the output is reset first, so no block is in use when it is unprepared.
    unsafe {
        waveOutReset(out);
        for b in blocks.iter_mut() {
            waveOutUnprepareHeader(out, &mut b.header, size);
        }
        waveOutClose(out);
    }
    played
}

/// Keeps `QUEUED` blocks in the output; once stopped, the last block fades out and the rest drains.
fn run(out: HWAVEOUT, blocks: &mut [Box<Block>], v: &mut Voice) -> Played {
    let size = size_of::<WAVEHDR>() as u32;
    let (mut next, mut live, mut finished, mut progress) = (0, 0, false, Instant::now());
    let mut heard = false;
    loop {
        while live < QUEUED && !finished {
            let stop = v.stopped();
            let b = &mut blocks[(next + live) % QUEUED];
            let more = v.player.fill(&mut b.data, if stop { 0.0 } else { v.target() });
            // SAFETY: the block is prepared and not in the output: it is new or has finished.
            if unsafe { waveOutWrite(out, &mut b.header, size) } != 0 {
                return if heard { Played::Lost } else { Played::Refused };
            }
            live += 1;
            finished = stop || !more;
        }
        if live == 0 {
            return Played::Done;
        }
        let header = &raw const blocks[next].header;
        // SAFETY: the pointer is into a live block; the driver sets the flag, so it is read volatile.
        let done = || unsafe { (&raw const (*header).dwFlags).read_volatile() } & WHDR_DONE != 0;
        while !done() {
            if progress.elapsed() > STALL {
                return if heard { Played::Lost } else { Played::Refused };
            }
            std::thread::sleep(POLL);
        }
        heard = true;
        progress = Instant::now();
        (next, live) = ((next + 1) % QUEUED, live - 1);
    }
}

/// Plays on the owner's channel, or on the default output when that one does not take it.
fn play_anywhere(v: &mut Voice) -> Played {
    let first = v.player.clone();
    let on_channel = find_output(SOUND_DEVICE).map_or(Played::Refused, |d| stream(d, v));
    if on_channel != Played::Refused {
        return on_channel;
    }
    v.player = first;
    stream(WAVE_MAPPER, v)
}

fn spawn(job: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().stack_size(STACK).spawn(job);
}

/// The alarm: the beeps again and again, until stopped. When the output fails or goes away it
/// looks for it again once a second. Only one thread of it lives at a time.
fn ring(slot: Arc<Mutex<()>>, mut v: Voice) {
    let _slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    while !v.stopped() {
        let first = v.player.clone();
        play_anywhere(&mut v);
        v.player = first;
        let until = Instant::now() + RETRY;
        while !v.stopped() && Instant::now() < until {
            std::thread::sleep(RETRY_STEP);
        }
    }
}

/// One kind of sound with its own turn: a newer one stops the older of its own kind only.
struct Lane {
    turn: Arc<AtomicU32>,
    level: Arc<AtomicU32>,
}

impl Lane {
    fn new() -> Lane {
        Lane { turn: Arc::new(AtomicU32::new(0)), level: Arc::new(AtomicU32::new(0)) }
    }

    /// Stops what plays and gives the voice of the next sound.
    fn next(&self, player: Player, volume: u32) -> Voice {
        self.level.store(volume, Ordering::Relaxed);
        let mine = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
        Voice { player, level: Arc::clone(&self.level), turn: Arc::clone(&self.turn), mine }
    }

    fn stop(&self) {
        self.turn.fetch_add(1, Ordering::Relaxed);
    }
}

pub struct Sound {
    chime: Arc<Vec<i16>>,
    beeps: Arc<Vec<i16>>,
    chime_lane: Lane,
    test_lane: Lane,
    alarm_lane: Lane,
    alarm_on: bool,
    slot: Arc<Mutex<()>>,
}

impl Sound {
    pub fn new() -> Sound {
        Sound {
            chime: Arc::new(chime_samples()),
            beeps: Arc::new(beep_cycle()),
            chime_lane: Lane::new(),
            test_lane: Lane::new(),
            alarm_lane: Lane::new(),
            alarm_on: false,
            slot: Arc::new(Mutex::new(())),
        }
    }

    fn gain(volume: u32) -> f32 {
        volume.min(100) as f32 / 100.0
    }

    /// Plays the chime once at `volume` percent without waiting; 0 makes no call at all.
    /// A newer chime stops the older one; the alarm goes on.
    pub fn chime(&mut self, volume: u32) {
        if volume == 0 {
            return;
        }
        let mut v = self.chime_lane.next(Player::new(&self.chime, false, None, Self::gain(volume)), volume);
        // The output is open only while it sounds: an open one keeps the PC from sleeping.
        spawn(move || {
            if !v.stopped() {
                play_anywhere(&mut v);
            }
        });
    }

    /// Starts the alarm at `volume` percent, or only changes its level when it rings; `None` stops it.
    pub fn alarm(&mut self, volume: Option<u32>) {
        let Some(volume) = volume.filter(|v| *v > 0) else {
            self.alarm_lane.stop();
            self.alarm_on = false;
            return;
        };
        if self.alarm_on {
            self.alarm_lane.level.store(volume, Ordering::Relaxed);
            return;
        }
        self.alarm_on = true;
        let v = self.alarm_lane.next(Player::new(&self.beeps, true, None, Self::gain(volume)), volume);
        let slot = Arc::clone(&self.slot);
        spawn(move || ring(slot, v));
    }

    /// Plays the chime once, or the beeps for a short while.
    pub fn test(&mut self, volume: u32, nonstop: bool) {
        let player = if nonstop {
            let limit = (f64::from(RATE) * TEST_BEEPS_MS as f64 / 1000.0) as usize;
            Player::new(&self.beeps, true, Some(limit), Self::gain(volume))
        } else {
            Player::new(&self.chime, false, None, Self::gain(volume))
        };
        let mut v = self.test_lane.next(player, volume);
        spawn(move || {
            if !v.stopped() {
                play_anywhere(&mut v);
            }
        });
    }

    pub fn set_test_level(&self, volume: u32) {
        self.test_lane.level.store(volume, Ordering::Relaxed);
    }

    pub fn stop_test(&self) {
        self.test_lane.stop();
    }

    /// Stops every sound.
    pub fn stop(&mut self) {
        self.chime_lane.stop();
        self.test_lane.stop();
        self.alarm_lane.stop();
        self.alarm_on = false;
    }
}

impl Default for Sound {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(s: &[i16]) -> f64 {
        f64::from(s.iter().map(|v| i32::from(*v).abs()).max().unwrap()) / 32767.0
    }

    /// The RMS of the loudest 100 ms, in dB below full scale.
    fn loudest_db(s: &[i16]) -> f64 {
        let win = (RATE / 10) as usize;
        let sq: Vec<f64> = s.iter().map(|v| (f64::from(*v) / 32767.0).powi(2)).collect();
        let mut sum: f64 = sq.iter().take(win).sum();
        let mut best = sum;
        for i in win..sq.len() {
            sum += sq[i] - sq[i - win];
            best = best.max(sum);
        }
        10.0 * (best / win as f64).log10()
    }

    #[test]
    fn the_chime_is_one_point_two_seconds_loud_and_ends_silent() {
        let s = chime_samples();
        assert_eq!(s.len(), 57_600);
        assert!((peak(&s) - 0.95).abs() < 0.001, "{}", peak(&s));
        assert!(loudest_db(&s) >= -6.0, "{}", loudest_db(&s));
        assert!(i32::from(s[0]).abs() < 10, "starts near zero");
        assert!(i32::from(*s.last().unwrap()).abs() < 10, "ends near zero");
    }

    #[test]
    fn the_chime_has_a_second_note_at_160_ms() {
        let s = chime_samples();
        let energy = |a: usize, b: usize| s[a..b].iter().map(|v| (f64::from(*v) / 32767.0).powi(2)).sum::<f64>();
        // a rise at 160 ms shows as more energy right after it than right before
        assert!(energy(7_680, 8_640) > energy(6_720, 7_680) * 0.5);
        assert!(s[7_680..7_700].iter().any(|v| *v != 0));
    }

    #[test]
    fn the_beeps_are_four_in_a_second_with_a_gap_of_45_ms() {
        let s = beep_cycle();
        assert_eq!(s.len(), 48_000);
        assert!((peak(&s) - 0.95).abs() < 0.001);
        assert!(loudest_db(&s) >= -6.0, "{}", loudest_db(&s));
        let sound = |from_ms: usize, to_ms: usize| s[from_ms * 48..to_ms * 48].iter().any(|v| i32::from(*v).abs() > 300);
        for k in 0..4 {
            let start = k * 125;
            assert!(sound(start + 5, start + 75), "beep {k}");
            assert!(!sound(start + 81, start + 124), "gap {k}");
        }
        assert!(!sound(456, 1000), "silence after the last");
    }

    #[test]
    fn the_loop_has_no_jump_at_its_seam() {
        let s = beep_cycle();
        assert_eq!((s[0], *s.last().unwrap()), (0, 0));
        // the beeps start and end on a ramp of 4 ms
        let first = s.iter().position(|v| *v != 0).unwrap();
        assert!(s[first..first + 20].iter().all(|v| i32::from(*v).abs() < 8_000));
    }

    #[test]
    fn volume_is_a_share_of_the_amplitude() {
        let ones = Arc::new(vec![1000_i16; 100]);
        let mut p = Player::new(&ones, false, None, 0.5);
        let mut out = [0_i16; 4];
        assert!(p.fill(&mut out, 0.5));
        assert_eq!(out, [500; 4]);
    }

    #[test]
    fn a_new_level_moves_in_a_straight_line_across_the_block() {
        let ones = Arc::new(vec![1000_i16; 100]);
        let mut p = Player::new(&ones, false, None, 1.0);
        let mut out = [0_i16; 4];
        p.fill(&mut out, 0.6);
        assert_eq!(out, [900, 800, 700, 600]);
        p.fill(&mut out, 0.6);
        assert_eq!(out, [600; 4]);
    }

    #[test]
    fn a_stop_fades_to_exactly_zero() {
        let ones = Arc::new(vec![1000_i16; 100]);
        let mut p = Player::new(&ones, true, None, 1.0);
        let mut out = [0_i16; 8];
        assert!(p.fill(&mut out, 0.0));
        assert_eq!(*out.last().unwrap(), 0);
        assert!(out.windows(2).all(|w| w[0] >= w[1]));
    }

    #[test]
    fn a_loop_wraps_and_a_limit_ends_it() {
        let two = Arc::new(vec![1_i16, 2]);
        let mut p = Player::new(&two, true, Some(5), 1.0);
        let mut out = [0_i16; 8];
        assert!(!p.fill(&mut out, 1.0));
        assert_eq!(out, [1, 2, 1, 2, 1, 0, 0, 0]);
        let mut once = Player::new(&two, false, None, 1.0);
        assert!(!once.fill(&mut out, 1.0));
        assert_eq!(out[..3], [1, 2, 0]);
    }

    #[test]
    fn an_unknown_output_is_not_found() {
        assert_eq!(find_output("no such output"), None);
    }

    #[test]
    fn a_newer_sound_of_a_lane_stops_the_older_and_a_stop_stops_all() {
        let lane = Lane::new();
        let ones = Arc::new(vec![1_i16]);
        let a = lane.next(Player::new(&ones, false, None, 1.0), 50);
        assert!(!a.stopped());
        let b = lane.next(Player::new(&ones, false, None, 1.0), 70);
        assert!(a.stopped() && !b.stopped());
        assert_eq!(b.target(), 0.7);
        lane.stop();
        assert!(b.stopped());
    }
}
