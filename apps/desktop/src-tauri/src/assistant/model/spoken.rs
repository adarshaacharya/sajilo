//! When a spoken request is over, and its sound as the model takes it.
//!
//! Only arithmetic on samples: the microphone is in `ears`, and this is
//! tested without one.

use std::time::Duration;

/// What the listening model takes, in samples a second.
pub const RATE: u32 = 16_000;

const BLOCK: Duration = Duration::from_millis(20);
/// Louder than an empty room. The loudest moment of the quietest recording
/// this was tried on is three times this.
const FAINT: f32 = 0.004;
/// A room noisier than this can't be told from speech, so the user ends the
/// request, or [`LONGEST`] does.
const NOISY: f32 = 0.01;
/// Shorter than any word: a click, or a key.
const A_WORD: Duration = Duration::from_millis(120);
/// A pause this long is the end. People stop to think for less.
const PAUSE: Duration = Duration::from_millis(1300);
const NOBODY: Duration = Duration::from_secs(7);
const LONGEST: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sofar {
    /// Still speaking, or about to.
    Listening,
    Finished,
    Nobody,
}

/// Follows a request as it is spoken.
pub struct Spoken {
    rate: u32,
    sound: Vec<f32>,
    /// Samples already looked at.
    judged: usize,
    /// The quietest block so far: the room itself.
    room: f32,
    loud: Duration,
    quiet: Duration,
}

impl Spoken {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            sound: Vec::new(),
            judged: 0,
            room: f32::MAX,
            loud: Duration::ZERO,
            quiet: Duration::ZERO,
        }
    }

    pub fn add(&mut self, samples: &[f32]) {
        self.sound.extend_from_slice(samples);
        let block = (self.rate as usize * BLOCK.as_millis() as usize / 1000).max(1);
        while self.sound.len() - self.judged >= block {
            let level = level(&self.sound[self.judged..self.judged + block]);
            self.judged += block;
            self.room = self.room.min(level);
            if level > (self.room * 3.0).clamp(FAINT, NOISY) {
                self.loud += BLOCK;
                self.quiet = Duration::ZERO;
            } else {
                self.quiet += BLOCK;
            }
        }
    }

    pub fn so_far(&self) -> Sofar {
        let long = Duration::from_secs_f64(self.sound.len() as f64 / f64::from(self.rate));
        if !self.has_words() {
            return if long >= NOBODY {
                Sofar::Nobody
            } else {
                Sofar::Listening
            };
        }
        if self.quiet >= PAUSE || long >= LONGEST {
            Sofar::Finished
        } else {
            Sofar::Listening
        }
    }

    /// How loud it was in the last moment: 0 for a quiet room, 1 for a loud
    /// voice. In steps the ear hears as even, so a soft voice shows too.
    pub fn loudness(&self) -> f32 {
        const QUIET: f32 = -52.0;
        const LOUD: f32 = -14.0;
        let moment = (self.rate as usize / 12).max(1); // a twelfth of a second
        let latest = &self.sound[self.sound.len().saturating_sub(moment)..];
        let decibels = 20.0 * level(latest).max(1e-6).log10();
        ((decibels - QUIET) / (LOUD - QUIET)).clamp(0.0, 1.0)
    }

    /// Whether there is anything to make words of.
    pub fn has_words(&self) -> bool {
        self.loud >= A_WORD
    }

    /// All of it, at [`RATE`].
    pub fn into_sound(self) -> Vec<f32> {
        at_rate(&self.sound, self.rate, RATE)
    }
}

/// How loud a stretch is: the root of its mean square.
fn level(samples: &[f32]) -> f32 {
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    (sum / samples.len().max(1) as f32).sqrt()
}

/// The same sound with `to` samples a second. A plain pick of every third
/// sample would fold hiss down into the voice, so each new one is weighed out
/// of its neighbours (a windowed sinc), leaving out what `to` can't hold.
fn at_rate(sound: &[f32], from: u32, to: u32) -> Vec<f32> {
    /// Crossings of zero on each side: more is sharper and slower.
    const SIDE: f64 = 16.0;
    if from == to || sound.is_empty() {
        return sound.to_vec();
    }
    let step = f64::from(from) / f64::from(to);
    let narrow = (1.0 / step).min(1.0);
    let reach = SIDE / narrow;
    let length = (sound.len() as f64 / step) as usize;
    (0..length)
        .map(|index| {
            let centre = index as f64 * step;
            let first = (centre - reach).ceil().max(0.0) as usize;
            let last = ((centre + reach) as usize).min(sound.len() - 1);
            let (mut sum, mut weights) = (0.0, 0.0);
            for (at, sample) in sound.iter().enumerate().take(last + 1).skip(first) {
                let away = at as f64 - centre;
                let window = 0.5 + 0.5 * (std::f64::consts::PI * away / reach).cos();
                let weight = sinc(away * narrow) * window;
                sum += f64::from(*sample) * weight;
                weights += weight;
            }
            (sum / weights) as f32
        })
        .collect()
}

fn sinc(x: f64) -> f64 {
    let turn = std::f64::consts::PI * x;
    if turn.abs() < 1e-9 {
        1.0
    } else {
        turn.sin() / turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIC: u32 = 48_000;

    fn tone(pitch: f32, loud: f32, millis: u32) -> Vec<f32> {
        (0..MIC / 1000 * millis)
            .map(|at| (at as f32 / MIC as f32 * pitch * std::f32::consts::TAU).sin() * loud)
            .collect()
    }

    /// Fed as a microphone gives it: a little at a time.
    fn after(parts: &[Vec<f32>]) -> Spoken {
        let mut spoken = Spoken::new(MIC);
        for chunk in parts.concat().chunks(441) {
            spoken.add(chunk);
        }
        spoken
    }

    #[test]
    fn a_soft_voice_shows_and_a_quiet_room_does_not() {
        let loudness = |parts: &[Vec<f32>]| after(parts).loudness();
        assert!(loudness(&[]) < 0.001);
        assert!(loudness(&[tone(90.0, 0.001, 300)]) < 0.001);
        let soft = loudness(&[tone(200.0, 0.02, 300)]);
        let loud = loudness(&[tone(200.0, 0.5, 300)]);
        assert!(soft > 0.2 && soft < loud && loud > 0.95, "{soft} {loud}");
        // Of the last moment, not of all of it.
        let over = [tone(200.0, 0.5, 300), tone(90.0, 0.001, 300)];
        assert!(loudness(&over) < 0.001);
    }

    #[test]
    fn it_ends_by_itself_after_a_pause_and_not_in_a_short_one() {
        let room = || tone(90.0, 0.001, 300);
        let word = || tone(200.0, 0.1, 500);
        let thinking = || tone(90.0, 0.001, 700);
        let silence = || tone(90.0, 0.001, 1500);
        assert_eq!(after(&[room(), word()]).so_far(), Sofar::Listening);
        let paused = after(&[room(), word(), thinking()]);
        assert_eq!(paused.so_far(), Sofar::Listening);
        let done = after(&[room(), word(), thinking(), word(), silence()]);
        assert_eq!(done.so_far(), Sofar::Finished);
        // Speaking before the microphone was open.
        assert_eq!(after(&[word(), silence()]).so_far(), Sofar::Finished);
    }

    #[test]
    fn silence_a_hum_or_a_click_is_nobody() {
        for sound in [
            vec![0.0; MIC as usize * 8],
            tone(50.0, 0.004, 8000),
            [
                tone(90.0, 0.001, 500),
                tone(900.0, 0.5, 40),
                tone(90.0, 0.001, 7500),
            ]
            .concat(),
        ] {
            let spoken = after(&[sound]);
            assert_eq!(spoken.so_far(), Sofar::Nobody);
            assert!(!spoken.has_words());
        }
    }

    #[test]
    fn it_never_goes_on_for_ever() {
        assert_eq!(after(&[tone(200.0, 0.2, 30_000)]).so_far(), Sofar::Finished);
    }

    #[test]
    fn a_voice_comes_through_the_change_of_rate_and_hiss_does_not() {
        for from in [48_000_u32, 44_100, 16_000, 8_000] {
            let wave = |pitch: f64| -> Vec<f32> {
                (0..from)
                    .map(|at| {
                        (f64::from(at) / f64::from(from) * pitch * std::f64::consts::TAU).sin()
                            as f32
                    })
                    .collect()
            };
            let voice = at_rate(&wave(1000.0), from, RATE);
            assert_eq!(voice.len(), RATE as usize, "{from}");
            for (at, sample) in voice.iter().enumerate().take(15_000).skip(1000) {
                let expected = (at as f64 / f64::from(RATE) * 1000.0 * std::f64::consts::TAU).sin();
                assert!((f64::from(*sample) - expected).abs() < 0.02, "{from} {at}");
            }
            if from > 2 * 12_000 {
                assert!(level(&at_rate(&wave(12_000.0), from, RATE)[1000..15_000]) < 0.01);
            }
        }
        assert!(at_rate(&[], 48_000, RATE).is_empty());
    }
}
