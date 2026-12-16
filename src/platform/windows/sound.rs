//! The end-of-countdown chime: two sine notes made once, played on the owner's sound channel.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Media::Audio::*;

use super::util::from_wide;
use crate::consts::SOUND_DEVICE;

const RATE: u32 = 48_000;
const NOTES: [(f64, f64); 2] = [(784.0, 0.0), (1046.5, 0.16)];
const PEAK: f64 = 0.32;
const FLOOR: f64 = 0.0001;
const ATTACK_S: f64 = 0.02;
const NOTE_S: f64 = 0.7;
const POLL: Duration = Duration::from_millis(15);
/// An output that has not finished this long after the sound should have ended is given up.
const STALL: Duration = Duration::from_secs(2);
const STACK: usize = 128 * 1024;

/// Gain of one note at `t` seconds from its start: exponential rise to the peak, then
/// exponential decay to the floor.
fn gain(t: f64) -> f64 {
    if t < 0.0 || t >= NOTE_S {
        0.0
    } else if t < ATTACK_S {
        FLOOR * (PEAK / FLOOR).powf(t / ATTACK_S)
    } else {
        PEAK * (FLOOR / PEAK).powf((t - ATTACK_S) / (NOTE_S - ATTACK_S))
    }
}

/// The chime at full volume, mono, 48 kHz, 16 bit.
pub fn chime_samples() -> Vec<i16> {
    let total = ((NOTES[1].1 + NOTE_S) * f64::from(RATE)).round() as usize;
    (0..total)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            let v: f64 = NOTES.iter().map(|&(hz, start)| gain(t - start) * (std::f64::consts::TAU * hz * (t - start)).sin()).sum();
            (v * f64::from(i16::MAX)).round() as i16
        })
        .collect()
}

/// The samples at `volume` percent.
fn scaled(samples: &[i16], volume: u32) -> Vec<i16> {
    let k = f64::from(volume.min(100)) / 100.0;
    samples.iter().map(|s| (f64::from(*s) * k).round() as i16).collect()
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

/// Plays the samples on one output and waits for the end, or until `turn` is no longer `mine`.
/// False when the output did not take the sound.
fn play_on(device: u32, samples: &mut [i16], turn: &AtomicU32, mine: u32) -> bool {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let header_size = size_of::<WAVEHDR>() as u32;
    // SAFETY: the header and the samples stay in place until the output is reset and the header
    // is released, which happens before this function returns.
    unsafe {
        let mut out: HWAVEOUT = std::ptr::null_mut();
        if waveOutOpen(&mut out, device, &format, 0, 0, CALLBACK_NULL) != 0 {
            return false;
        }
        let mut header: WAVEHDR = std::mem::zeroed();
        header.lpData = samples.as_mut_ptr().cast();
        header.dwBufferLength = size_of_val(samples) as u32;
        let header = &raw mut header;
        let taken = waveOutPrepareHeader(out, header, header_size) == 0 && waveOutWrite(out, header, header_size) == 0;
        if taken {
            let limit = Instant::now() + Duration::from_secs_f64(samples.len() as f64 / f64::from(RATE)) + STALL;
            let playing = || (&raw const (*header).dwFlags).read_volatile() & WHDR_DONE == 0;
            while playing() && turn.load(Ordering::Relaxed) == mine && Instant::now() < limit {
                std::thread::sleep(POLL);
            }
        }
        waveOutReset(out);
        waveOutUnprepareHeader(out, header, header_size);
        waveOutClose(out);
        taken
    }
}

pub struct Chime {
    samples: Vec<i16>,
    /// Counts plays and stops: a sound ends as soon as it is not the latest one.
    turn: Arc<AtomicU32>,
}

impl Chime {
    pub fn new() -> Chime {
        Chime { samples: chime_samples(), turn: Arc::new(AtomicU32::new(0)) }
    }

    /// Plays at `volume` percent without waiting; 0 makes no call at all. Without the owner's
    /// channel the sound goes to the default output.
    pub fn play(&mut self, volume: u32) {
        if volume == 0 {
            return;
        }
        let mine = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
        let turn = Arc::clone(&self.turn);
        let mut samples = scaled(&self.samples, volume);
        // The output is open only while it sounds: an open one keeps the PC from sleeping.
        let _ = std::thread::Builder::new().stack_size(STACK).spawn(move || {
            let played = find_output(SOUND_DEVICE).is_some_and(|d| play_on(d, &mut samples, &turn, mine));
            if !played {
                play_on(WAVE_MAPPER, &mut samples, &turn, mine);
            }
        });
    }

    pub fn stop(&self) {
        self.turn.fetch_add(1, Ordering::Relaxed);
    }
}

impl Default for Chime {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Chime {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_and_peak_follow_the_recipe() {
        let s = chime_samples();
        assert_eq!(s.len(), (0.86 * 48_000.0) as usize);
        let peak = s.iter().map(|v| i32::from(*v).abs()).max().unwrap();
        assert!((0.30 * 32767.0..0.40 * 32767.0).contains(&f64::from(peak)), "{peak}");
        assert!(i32::from(s[0]).abs() < 10, "starts silent");
        assert!(i32::from(*s.last().unwrap()).abs() < 20, "ends silent");
    }

    #[test]
    fn second_note_starts_at_160_ms() {
        assert_eq!(gain(-0.001), 0.0);
        assert!((gain(0.02) - PEAK).abs() < 1e-9);
        assert!((gain(0.6999) - FLOOR).abs() < 1e-4);
    }

    #[test]
    fn volume_scales_the_samples() {
        assert_eq!(scaled(&[1000, -1000], 50), [500, -500]);
        assert_eq!(scaled(&[1000], 300), [1000]);
    }

    #[test]
    fn an_unknown_output_is_not_found() {
        assert_eq!(find_output("no such output"), None);
    }
}
