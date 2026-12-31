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
/// A microphone that wakes up gives nothing but zeros at first, a wireless one
/// for a second or two. Longer than this is one that gives zeros whenever it
/// is quiet.
const WAKING: Duration = Duration::from_secs(3);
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
    /// What came before the microphone heard anything, in samples.
    waking: usize,
    sound: Vec<f32>,
    /// Samples already looked at.
    judged: usize,
    /// The start of `sound` at [`RATE`]: all of it that later sound can't
    /// change any more.
    heard: Vec<f32>,
    /// The quietest block so far: the room itself.
    room: f32,
    loud: Duration,
    quiet: Duration,
}

impl Spoken {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            waking: 0,
            sound: Vec::new(),
            judged: 0,
            heard: Vec::new(),
            room: f32::MAX,
            loud: Duration::ZERO,
            quiet: Duration::ZERO,
        }
    }

    pub fn add(&mut self, samples: &[f32]) {
        // Left out: a room is never that quiet, and would seem loud after it.
        if !self.is_awake()
            && self.time(self.waking) < WAKING
            && samples.iter().all(|sample| *sample == 0.0)
        {
            self.waking += samples.len();
            return;
        }
        self.sound.extend_from_slice(samples);
        at_rate(&self.sound, self.rate, &mut self.heard, false);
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

    /// Whether the microphone hears: what is said before that is lost.
    pub fn is_awake(&self) -> bool {
        !self.sound.is_empty()
    }

    fn time(&self, samples: usize) -> Duration {
        Duration::from_secs_f64(samples as f64 / f64::from(self.rate))
    }

    pub fn so_far(&self) -> Sofar {
        let long = self.time(self.sound.len());
        if !self.has_words() {
            return if self.time(self.waking) + long >= NOBODY {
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

    /// How much of the pause that ends it has gone by, 0 to 1.
    pub fn pause(&self) -> f32 {
        if self.has_words() {
            (self.quiet.as_secs_f32() / PAUSE.as_secs_f32()).min(1.0)
        } else {
            0.0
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

    /// What was said so far, at [`RATE`].
    pub fn heard(&self) -> &[f32] {
        &self.heard
    }

    /// All of it, at [`RATE`].
    pub fn into_sound(mut self) -> Vec<f32> {
        at_rate(&self.sound, self.rate, &mut self.heard, true);
        self.heard
    }
}

/// The words to show while someone is still speaking.
///
/// The model doesn't follow a voice: it is given the sound so far again and
/// again, and gets the word being spoken wrong until it is over. So a word
/// counts once two hearings in a row have it.
#[derive(Default)]
pub struct Sure {
    last: Vec<String>,
    shown: String,
}

impl Sure {
    /// Takes what was heard this time; the words to show, when they changed.
    pub fn hear(&mut self, text: &str) -> Option<&str> {
        let now: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let agreed = now
            .iter()
            .zip(&self.last)
            .take_while(|(now, last)| now == last)
            .count();
        let words = now[..agreed].join(" ");
        self.last = now;
        // Never fewer: the next hearing mostly has them again.
        if words.is_empty() || self.shown.starts_with(&words) {
            return None;
        }
        self.shown = words;
        Some(&self.shown)
    }
}

/// How loud a stretch is: the root of its mean square.
fn level(samples: &[f32]) -> f32 {
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    (sum / samples.len().max(1) as f32).sqrt()
}

/// The same sound with [`RATE`] samples a second. A plain pick of every third
/// sample would fold hiss down into the voice, so each new one is weighed out
/// of its neighbours (a windowed sinc), leaving out what that rate can't hold.
///
/// Goes on where `made` stops. Unless this is `all` of the sound, it leaves
/// out the end, which the sound to come has a part in.
fn at_rate(sound: &[f32], from: u32, made: &mut Vec<f32>, all: bool) {
    /// Crossings of zero on each side: more is sharper and slower.
    const SIDE: f64 = 16.0;
    if from == RATE {
        made.extend_from_slice(&sound[made.len()..]);
        return;
    }
    let to = RATE;
    let step = f64::from(from) / f64::from(to);
    let narrow = (1.0 / step).min(1.0);
    let reach = SIDE / narrow;
    let ready = if all {
        sound.len() as f64
    } else {
        sound.len() as f64 - reach - 1.0
    };
    let length = (ready / step).max(0.0) as usize;
    for index in made.len()..length {
        made.push({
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
        });
    }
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
    fn it_hears_once_there_is_more_than_zeros() {
        let zeros = |millis| tone(200.0, 0.0, millis);
        let hum = || tone(50.0, 0.009, 500);
        assert!(!after(&[]).is_awake());
        assert!(!after(&[zeros(1500)]).is_awake());
        let awake = after(&[zeros(1500), hum()]);
        assert!(awake.is_awake());
        assert!(
            !awake.has_words(),
            "a hum is no voice after the zeros either"
        );
        let word = after(&[zeros(600), hum(), tone(200.0, 0.1, 500)]);
        assert!(word.has_words());
        // Some microphones give zeros whenever it is quiet.
        let gated = after(&[zeros(3500), tone(200.0, 0.1, 500), zeros(1500)]);
        assert_eq!(gated.so_far(), Sofar::Finished);
        assert!(after(&[zeros(3500)]).is_awake());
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
            let at_rate = |sound: &[f32]| {
                let mut made = Vec::new();
                super::at_rate(sound, from, &mut made, true);
                made
            };
            let voice = at_rate(&wave(1000.0));
            assert_eq!(voice.len(), RATE as usize, "{from}");
            for (at, sample) in voice.iter().enumerate().take(15_000).skip(1000) {
                let expected = (at as f64 / f64::from(RATE) * 1000.0 * std::f64::consts::TAU).sin();
                assert!((f64::from(*sample) - expected).abs() < 0.02, "{from} {at}");
            }
            if from > 2 * 12_000 {
                assert!(level(&at_rate(&wave(12_000.0))[1000..15_000]) < 0.01);
            }
        }
    }

    #[test]
    fn a_little_at_a_time_gives_the_same_sound() {
        let sound = [tone(200.0, 0.3, 400), tone(700.0, 0.1, 300)].concat();
        let mut whole = Vec::new();
        at_rate(&sound, MIC, &mut whole, true);
        let spoken = after(&[sound]);
        let sofar = spoken.heard().to_vec();
        assert!(whole.len() - sofar.len() < 40, "{}", sofar.len());
        assert_eq!(sofar[..], whole[..sofar.len()]);
        assert_eq!(spoken.into_sound(), whole);
        assert!(Spoken::new(MIC).into_sound().is_empty());
    }

    #[test]
    fn the_ring_fills_only_after_someone_spoke() {
        let quiet = |millis| tone(90.0, 0.001, millis);
        assert!(after(&[quiet(2000)]).pause() < 0.001);
        let word = [quiet(300), tone(200.0, 0.1, 500)].concat();
        assert!(after(std::slice::from_ref(&word)).pause() < 0.05);
        let half = after(&[word.clone(), quiet(650)]).pause();
        assert!((0.4..0.6).contains(&half), "{half}");
        assert!(after(&[word, quiet(1500)]).pause() > 0.99);
    }

    #[test]
    fn a_word_shows_once_it_was_heard_twice() {
        let mut sure = Sure::default();
        assert_eq!(sure.hear(""), None);
        assert_eq!(sure.hear("आजको"), None);
        assert_eq!(sure.hear("आज कति"), None, "the first guess was wrong");
        assert_eq!(sure.hear("आज कति गर्दै"), Some("आज कति"));
        assert_eq!(sure.hear("आज"), None, "never fewer");
        assert_eq!(sure.hear("आज कति गते हो"), None);
        assert_eq!(sure.hear("आज कति गते हो"), Some("आज कति गते हो"));
    }
}
