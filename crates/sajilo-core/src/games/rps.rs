//! रक पेपर सिजर: rock paper scissors against the computer, first to
//! three. The same hand twice is a draw, and the round is thrown again.
//!
//! The computer's hand is locked before the player picks: it is chosen when
//! the round before ends, and kept in the state. It can play the odds, but
//! it can never answer the hand it was just shown.
//!
//! Easy often throws the same hand again, a habit a player can spot and
//! beat; Medium is pure chance; Hard looks for the player's habits in their
//! last throws and plays what beats them, with enough chance left in that it
//! can't be led on.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::sudoku::Rng;

/// Rounds that win a match.
pub const TO_WIN: u8 = 3;
/// How many of the player's rounds are remembered, over every match: one
/// match is only a few throws, too few to learn anything from.
const REMEMBERED: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub enum RpsHand {
    Rock,
    Paper,
    Scissors,
}

impl RpsHand {
    /// In an order where each hand is beaten by the one after it.
    pub const ALL: [Self; 3] = [Self::Rock, Self::Paper, Self::Scissors];

    fn index(self) -> usize {
        self as usize
    }

    /// The hand `steps` along the circle of [`Self::ALL`].
    fn along(self, steps: usize) -> Self {
        Self::ALL[(self.index() + steps) % 3]
    }

    /// The hand that beats this one.
    pub fn beaten_by(self) -> Self {
        self.along(1)
    }

    fn random(rng: &mut Rng) -> Self {
        Self::ALL[rng.below(3)]
    }
}

/// How a round, or a match, went for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub enum RpsResult {
    Won,
    Lost,
    Draw,
}

impl RpsResult {
    const ALL: [Self; 3] = [Self::Won, Self::Lost, Self::Draw];

    fn of(you: RpsHand, computer: RpsHand) -> Self {
        if you == computer {
            Self::Draw
        } else if computer.beaten_by() == you {
            Self::Won
        } else {
            Self::Lost
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub enum RpsLevel {
    Easy,
    #[default]
    Medium,
    Hard,
}

impl RpsLevel {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Medium, Self::Hard];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct RpsRound {
    pub you: RpsHand,
    pub computer: RpsHand,
    pub result: RpsResult,
}

/// Something the player does often: after a round that went `after`, they
/// throw `hand`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct RpsHabit {
    pub after: RpsResult,
    pub hand: RpsHand,
}

/// The ways Hard has of guessing the next hand. Each looks up what followed
/// the last time things stood as they do now.
#[derive(Clone, Copy)]
enum Guess {
    /// The hand thrown most.
    Favourite,
    /// What follows this hand.
    AfterHand,
    /// What follows this hand with this result.
    AfterRound,
    /// What follows the last two hands.
    AfterTwo,
    /// Whether the player stays or moves on after this result, and which way.
    Move,
}

impl Guess {
    const ALL: [Self; 5] = [
        Self::Favourite,
        Self::AfterHand,
        Self::AfterRound,
        Self::AfterTwo,
        Self::Move,
    ];
    /// The most situations any guess tells apart.
    const SITUATIONS: usize = 9;

    /// Where things stand after `past`, as a row of the guess's counts.
    fn situation(self, past: &[RpsRound]) -> Option<usize> {
        let last = past.last();
        match self {
            Self::Favourite => Some(0),
            Self::AfterHand => last.map(|round| round.you.index()),
            Self::AfterRound => last.map(|round| round.you.index() * 3 + round.result as usize),
            Self::AfterTwo => {
                let before = past.len().checked_sub(2).map(|at| past[at])?;
                last.map(|round| before.you.index() * 3 + round.you.index())
            }
            Self::Move => last.map(|round| round.result as usize),
        }
    }

    /// `hand` as this guess counts it: itself, or for [`Self::Move`] how far
    /// it is from the hand before.
    fn count_as(self, hand: RpsHand, past: &[RpsRound]) -> usize {
        match (self, past.last()) {
            (Self::Move, Some(last)) => (hand.index() + 3 - last.you.index()) % 3,
            _ => hand.index(),
        }
    }

    fn hand(self, counted: usize, past: &[RpsRound]) -> RpsHand {
        match (self, past.last()) {
            (Self::Move, Some(last)) => last.you.along(counted),
            _ => RpsHand::ALL[counted],
        }
    }

    /// The hand this guess expects next, and how well it has guessed so far,
    /// lately most of all. Above zero is better than chance.
    fn read(self, past: &[RpsRound]) -> Option<(RpsHand, f64)> {
        /// How much a guess still counts one round later.
        const FADE: f64 = 0.94;
        let mut counts = [[0.0_f64; 3]; Self::SITUATIONS];
        let mut score = 0.0;
        let expected = |counts: &[f64; 3]| {
            let most = counts.iter().copied().fold(0.0, f64::max);
            (most > 0.0)
                .then(|| counts.iter().position(|count| *count == most))
                .flatten()
        };
        for (at, round) in past.iter().enumerate() {
            let before = &past[..at];
            let Some(row) = self.situation(before) else {
                continue;
            };
            let thrown = self.count_as(round.you, before);
            if let Some(guess) = expected(&counts[row]) {
                // Chance is right one time in three, which adds up to nothing.
                score = score * FADE + if guess == thrown { 1.0 } else { -0.5 };
            }
            for count in &mut counts[row] {
                *count *= FADE;
            }
            counts[row][thrown] += 1.0;
        }
        let guess = expected(&counts[self.situation(past)?])?;
        Some((self.hand(guess, past), score))
    }
}

/// The hand Hard expects next, when some way of guessing has been working.
fn expected_hand(past: &[RpsRound]) -> Option<RpsHand> {
    Guess::ALL
        .iter()
        .filter_map(|guess| guess.read(past))
        .filter(|(_, score)| *score > 1.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(hand, _)| hand)
}

/// The computer's hand for the next round, from the rounds already played.
fn choose(level: RpsLevel, last: Option<RpsHand>, past: &[RpsRound], rng: &mut Rng) -> RpsHand {
    match level {
        RpsLevel::Easy => match last {
            Some(hand) if rng.below(5) < 3 => hand,
            _ => RpsHand::random(rng),
        },
        RpsLevel::Medium => RpsHand::random(rng),
        RpsLevel::Hard => match expected_hand(past) {
            Some(hand) if rng.below(5) < 4 => hand.beaten_by(),
            _ => RpsHand::random(rng),
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpsGame {
    pub level: RpsLevel,
    /// The computer's hand for the round about to be thrown. It never
    /// leaves the state: the screen is not told.
    locked: RpsHand,
    pub rounds: Vec<RpsRound>,
    seed: u64,
}

impl RpsGame {
    fn new(level: RpsLevel, past: &VecDeque<RpsRound>, seed: u64) -> Self {
        let mut game = Self {
            level,
            locked: RpsHand::Rock,
            rounds: Vec::new(),
            seed,
        };
        game.lock(past);
        game
    }

    fn lock(&mut self, past: &VecDeque<RpsRound>) {
        let mut rng = Rng(self.seed);
        let past: Vec<RpsRound> = past.iter().copied().collect();
        let last = self.rounds.last().map(|round| round.computer);
        self.locked = choose(self.level, last, &past, &mut rng);
        self.seed = rng.next();
    }

    /// Rounds that went `result` for the player.
    pub fn count(&self, result: RpsResult) -> u8 {
        self.rounds
            .iter()
            .filter(|round| round.result == result)
            .count() as u8
    }

    /// The match, once it is decided: won or lost, never drawn.
    pub fn outcome(&self) -> Option<RpsResult> {
        [RpsResult::Won, RpsResult::Lost]
            .into_iter()
            .find(|result| self.count(*result) >= TO_WIN)
    }
}

/// Matches finished at each level: easy, medium, hard; and rounds won in a
/// row, which a draw leaves as it was.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct RpsStats {
    pub won: Vec<u32>,
    pub lost: Vec<u32>,
    pub run: u32,
    pub best_run: u32,
}

impl RpsStats {
    fn round(&mut self, result: RpsResult) {
        match result {
            RpsResult::Won => {
                self.run += 1;
                self.best_run = self.best_run.max(self.run);
            }
            RpsResult::Lost => self.run = 0,
            RpsResult::Draw => {}
        }
    }

    fn finished(&mut self, level: RpsLevel, outcome: RpsResult) {
        for list in [&mut self.won, &mut self.lost] {
            list.resize(RpsLevel::ALL.len(), 0);
        }
        match outcome {
            RpsResult::Won => self.won[level.index()] += 1,
            RpsResult::Lost => self.lost[level.index()] += 1,
            RpsResult::Draw => {}
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RpsState {
    pub game: Option<RpsGame>,
    pub stats: RpsStats,
    /// The player's latest rounds over every match, oldest first.
    past: VecDeque<RpsRound>,
}

impl RpsState {
    pub fn start(&mut self, level: RpsLevel, seed: u64) {
        self.game = Some(RpsGame::new(level, &self.past, seed));
    }

    /// Throws `hand` against the one already locked, then locks the next.
    /// `None` when there is no match under way.
    pub fn throw(&mut self, hand: RpsHand) -> Option<RpsRound> {
        let game = self.game.as_mut().filter(|game| game.outcome().is_none())?;
        let round = RpsRound {
            you: hand,
            computer: game.locked,
            result: RpsResult::of(hand, game.locked),
        };
        game.rounds.push(round);
        self.past.push_back(round);
        while self.past.len() > REMEMBERED {
            self.past.pop_front();
        }
        self.stats.round(round.result);
        match game.outcome() {
            Some(outcome) => self.stats.finished(game.level, outcome),
            None => game.lock(&self.past),
        }
        Some(round)
    }

    /// The player's clearest habit, for the end of a Hard match: only one
    /// seen often enough to be worth saying, and true most of the time.
    pub fn habit(&self) -> Option<RpsHabit> {
        const SEEN: usize = 8;
        const SHARE: f64 = 0.55;
        let mut clearest: Option<(RpsHabit, f64)> = None;
        for after in RpsResult::ALL {
            let mut counts = [0_usize; 3];
            for (before, next) in self.past.iter().zip(self.past.iter().skip(1)) {
                if before.result == after {
                    counts[next.you.index()] += 1;
                }
            }
            let seen: usize = counts.iter().sum();
            if seen < SEEN {
                continue;
            }
            for hand in RpsHand::ALL {
                let share = counts[hand.index()] as f64 / seen as f64;
                if share >= SHARE && clearest.is_none_or(|(_, best)| share > best) {
                    clearest = Some((RpsHabit { after, hand }, share));
                }
            }
        }
        clearest.map(|(habit, _)| habit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RpsHand::{Paper, Rock, Scissors};

    /// Enough rounds that luck moves a share by about one in a hundred.
    const THROWS: u32 = 4_000;

    /// The player's share of decided rounds over many matches, throwing as
    /// `player` says from the rounds so far.
    fn share_won(
        level: RpsLevel,
        mut player: impl FnMut(&VecDeque<RpsRound>, &mut Rng) -> RpsHand,
    ) -> f64 {
        let mut state = RpsState::default();
        let mut rng = Rng(99);
        let (mut won, mut lost) = (0_u32, 0_u32);
        for match_seed in 0.. {
            state.start(level, match_seed);
            while state.game.as_ref().unwrap().outcome().is_none() {
                let hand = player(&state.past, &mut rng);
                match state.throw(hand).unwrap().result {
                    RpsResult::Won => won += 1,
                    RpsResult::Lost => lost += 1,
                    RpsResult::Draw => {}
                }
                if won + lost >= THROWS {
                    return f64::from(won) / f64::from(won + lost);
                }
            }
        }
        unreachable!()
    }

    fn is_even(share: f64) -> bool {
        (0.47..=0.53).contains(&share)
    }

    #[test]
    fn each_hand_beats_one_and_loses_to_one() {
        assert_eq!(RpsResult::of(Rock, Scissors), RpsResult::Won);
        assert_eq!(RpsResult::of(Paper, Rock), RpsResult::Won);
        assert_eq!(RpsResult::of(Scissors, Paper), RpsResult::Won);
        assert_eq!(RpsResult::of(Scissors, Rock), RpsResult::Lost);
        for hand in RpsHand::ALL {
            assert_eq!(RpsResult::of(hand, hand), RpsResult::Draw);
        }
    }

    #[test]
    fn a_match_ends_at_three_and_counts_once() {
        let mut state = RpsState::default();
        state.start(RpsLevel::Medium, 4);
        while state.throw(Rock).is_some() {}
        let game = state.game.as_ref().unwrap();
        let (won, lost) = (game.count(RpsResult::Won), game.count(RpsResult::Lost));
        assert_eq!(won.max(lost), TO_WIN);
        assert!(won.min(lost) < TO_WIN);
        let finished: u32 = state.stats.won.iter().chain(&state.stats.lost).sum();
        assert_eq!(finished, 1);
    }

    #[test]
    fn no_match_no_throw() {
        assert_eq!(RpsState::default().throw(Rock), None);
    }

    /// Whatever the player picks, the computer shows the hand it had locked.
    #[test]
    fn the_computer_cannot_change_its_hand() {
        for level in RpsLevel::ALL {
            for seed in 0..50 {
                let mut state = RpsState::default();
                state.start(level, seed);
                state.throw(Rock);
                let shown = RpsHand::ALL.map(|hand| state.clone().throw(hand).unwrap().computer);
                assert!(shown.iter().all(|hand| *hand == shown[0]));
            }
        }
    }

    #[test]
    fn medium_is_even_against_anyone() {
        assert!(is_even(share_won(RpsLevel::Medium, |_, _| Rock)));
        assert!(is_even(share_won(RpsLevel::Medium, |_, rng| {
            RpsHand::random(rng)
        })));
    }

    #[test]
    fn easy_can_be_read() {
        let share = share_won(RpsLevel::Easy, |past, _| {
            past.back().map_or(Paper, |last| last.computer.beaten_by())
        });
        assert!(share > 0.7, "won only {share}");
    }

    #[test]
    fn hard_beats_habits() {
        let repeats = share_won(RpsLevel::Hard, |_, _| Rock);
        let cycles = share_won(RpsLevel::Hard, |past, _| {
            past.back().map_or(Rock, |last| last.you.along(1))
        });
        // Stays after a win; after anything else, moves on two times in three.
        let shifts = share_won(RpsLevel::Hard, |past, rng| match past.back() {
            Some(last) if last.result == RpsResult::Won => last.you,
            Some(last) if rng.below(3) < 2 => last.you.along(1),
            _ => RpsHand::random(rng),
        });
        for (player, share) in [("repeats", repeats), ("cycles", cycles), ("shifts", shifts)] {
            assert!(share < 0.4, "a player who {player} won {share}");
        }
    }

    #[test]
    fn hard_is_even_against_chance() {
        let share = share_won(RpsLevel::Hard, |_, rng| RpsHand::random(rng));
        assert!(is_even(share), "won {share}");
    }

    #[test]
    fn a_draw_keeps_the_run_and_a_loss_ends_it() {
        let mut stats = RpsStats::default();
        for result in [RpsResult::Won, RpsResult::Draw, RpsResult::Won] {
            stats.round(result);
        }
        assert_eq!((stats.run, stats.best_run), (2, 2));
        stats.round(RpsResult::Lost);
        assert_eq!((stats.run, stats.best_run), (0, 2));
    }

    #[test]
    fn a_habit_is_named_only_once_it_is_clear() {
        let round = |you, result| RpsRound {
            you,
            computer: Rock,
            result,
        };
        let mut state = RpsState::default();
        for _ in 0..7 {
            state.past.push_back(round(Paper, RpsResult::Lost));
            state.past.push_back(round(Rock, RpsResult::Draw));
        }
        assert_eq!(state.habit(), None, "seven times is too few");
        for _ in 0..3 {
            state.past.push_back(round(Scissors, RpsResult::Lost));
            state.past.push_back(round(Rock, RpsResult::Draw));
        }
        assert_eq!(
            state.habit(),
            Some(RpsHabit {
                after: RpsResult::Lost,
                hand: Rock
            })
        );
    }

    #[test]
    fn only_the_latest_rounds_are_remembered() {
        let mut state = RpsState::default();
        for seed in 0..200 {
            state.start(RpsLevel::Hard, seed);
            while state.throw(Paper).is_some() {}
        }
        assert_eq!(state.past.len(), REMEMBERED);
    }
}
