use std::fmt;

use serde::{Deserialize, Serialize};

use crate::rng::SeededRng;

/// Canonical CCRU ritual card game mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum GameMode {
    /// Standard Decadence: 36-card pack (ranks 1..=9 x 4 suits), pairs sum to 10.
    #[default]
    Decadence,
    /// Subdecadence: 40-card pack (ranks 1..=9 x 4 suits + 4 Queens of value 0),
    /// pairs sum to 9 (Numogram Syzygies).
    Subdecadence,
}

impl GameMode {
    /// Target sum required for a Set-2 card to pair with a Set-1 card.
    pub const fn pair_target(self) -> u8 {
        match self {
            GameMode::Decadence => 10,
            GameMode::Subdecadence => 9,
        }
    }

    /// Number of cards in the canonical single pack for this mode.
    pub const fn deck_size(self) -> usize {
        match self {
            GameMode::Decadence => 36,
            GameMode::Subdecadence => 40,
        }
    }

    /// Human-readable canonical mode name.
    pub const fn label(self) -> &'static str {
        match self {
            GameMode::Decadence => "Decadence",
            GameMode::Subdecadence => "Subdecadence",
        }
    }
}

/// Standard four playing-card suits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];

    pub const fn symbol(self) -> &'static str {
        match self {
            Suit::Spades => "♠",
            Suit::Hearts => "♥",
            Suit::Diamonds => "♦",
            Suit::Clubs => "♣",
        }
    }

    pub const fn code(self) -> char {
        match self {
            Suit::Spades => 'S',
            Suit::Hearts => 'H',
            Suit::Diamonds => 'D',
            Suit::Clubs => 'C',
        }
    }
}

/// Canonical card rank (Ace=1 through Nine=9, plus Queen=0 in Subdecadence).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Rank {
    Queen = 0,
    Ace = 1,
    Two = 2,
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    Seven = 7,
    Eight = 8,
    Nine = 9,
}

impl Rank {
    pub const DECADENCE_RANKS: [Rank; 9] = [
        Rank::Ace,
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
    ];

    pub const SUBDECADENCE_RANKS: [Rank; 10] = [
        Rank::Queen,
        Rank::Ace,
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
    ];

    /// Numeric decamantic value (`0` for Queen, `1..=9` for Ace..Nine).
    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Short face label (`"Q"`, `"A"`, `"2"`..`"9"`).
    pub const fn short_label(self) -> &'static str {
        match self {
            Rank::Queen => "Q",
            Rank::Ace => "A",
            Rank::Two => "2",
            Rank::Three => "3",
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
        }
    }

    /// Construct a `Rank` from its numeric value (`0..=9`).
    pub const fn from_value(v: u8) -> Option<Self> {
        match v {
            0 => Some(Rank::Queen),
            1 => Some(Rank::Ace),
            2 => Some(Rank::Two),
            3 => Some(Rank::Three),
            4 => Some(Rank::Four),
            5 => Some(Rank::Five),
            6 => Some(Rank::Six),
            7 => Some(Rank::Seven),
            8 => Some(Rank::Eight),
            9 => Some(Rank::Nine),
            _ => None,
        }
    }
}

/// A single playing card from the canonical Decadence or Subdecadence pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
}

impl Card {
    pub const fn new(suit: Suit, rank: Rank) -> Self {
        Self { suit, rank }
    }

    /// Numeric value of this card (`0` for Queen, `1..=9` for Ace..Nine).
    pub const fn value(self) -> u8 {
        self.rank.value()
    }

    /// Returns `true` if `self` and `other` sum to `mode.pair_target()`.
    pub const fn pairs_with(self, other: Card, mode: GameMode) -> bool {
        self.value() + other.value() == mode.pair_target()
    }

    /// Score awarded when `self` and `other` form a valid pair: `|a - b|`.
    pub const fn pair_score(self, other: Card) -> i32 {
        self.value().abs_diff(other.value()) as i32
    }

    /// Short compact code such as `"9S"` or `"QH"`.
    pub fn short_code(self) -> String {
        format!("{}{}", self.rank.short_label(), self.suit.code())
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank.short_label(), self.suit.symbol())
    }
}

/// Canonical Decadence (36-card) or Subdecadence (40-card) deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deck {
    cards: Vec<Card>,
}

impl Deck {
    /// Build an unshuffled canonical deck for the given mode.
    pub fn canonical(mode: GameMode) -> Self {
        let mut cards = Vec::with_capacity(mode.deck_size());
        let ranks: &[Rank] = match mode {
            GameMode::Decadence => &Rank::DECADENCE_RANKS,
            GameMode::Subdecadence => &Rank::SUBDECADENCE_RANKS,
        };
        for &suit in &Suit::ALL {
            for &rank in ranks {
                cards.push(Card::new(suit, rank));
            }
        }
        Self { cards }
    }

    /// Build and deterministically shuffle a canonical deck.
    pub fn shuffled(mode: GameMode, rng: &mut SeededRng) -> Self {
        let mut deck = Self::canonical(mode);
        deck.shuffle(rng);
        deck
    }

    /// Construct a deck with an explicit draw order (first element is drawn first).
    pub fn from_draw_order(mut draw_order: Vec<Card>) -> Self {
        draw_order.reverse();
        Self { cards: draw_order }
    }

    /// Shuffle the remaining cards in-place.
    pub fn shuffle(&mut self, rng: &mut SeededRng) {
        rng.shuffle(&mut self.cards);
    }

    /// Draw the next card from the top of the deck.
    pub fn draw(&mut self) -> Option<Card> {
        self.cards.pop()
    }

    /// Number of cards remaining in the deck.
    pub fn remaining(&self) -> usize {
        self.cards.len()
    }

    /// Inspect remaining cards (top of deck is the last element).
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }
}
