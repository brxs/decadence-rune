use std::fmt;

use serde::{Deserialize, Serialize};

use crate::deck::{Card, Deck, GameMode};
use crate::lore::{syzygy_for_pair, StationId, SyzygySnapshot};
use crate::pandemonium::{angelic_readout, invoke_for_score, AngelicReadout, DemonSnapshot};
use crate::protocol::{
    AvatarId, ChannelingState, ClientMsg, GameEvent, GameSnapshot, PlayerId, PlayerInfo,
};
use crate::rng::SeededRng;

/// Configuration knobs for `GameEngine`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameConfig {
    /// When `true`, if a Set-2 card matches multiple available Set-1 stations and no
    /// explicit `station_choice` was passed in `CommitChannel`, the engine pauses in
    /// `GamePhase::AwaitingStationChoice` so the active player can pick a station.
    ///
    /// When `false` (default), the engine auto-picks the deterministic default station
    /// (lowest canonical `StationId`, 1..=5) unless `station_choice` is explicitly provided.
    pub prompt_on_ambiguous_pair: bool,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            prompt_on_ambiguous_pair: false,
        }
    }
}

/// Current lifecycle phase of the multiplayer ritual state machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum GamePhase {
    /// Host is gathering participants and selecting `GameMode`.
    Lobby,
    /// Active player is channeling the next card (Set-1 indices `0..5`, Set-2 indices `5..10`).
    AwaitingChannel,
    /// A Set-2 card matched multiple available Set-1 stations; active player selects one.
    AwaitingStationChoice {
        card: Card,
        candidates: Vec<StationId>,
        default_station: StationId,
    },
    /// Active player must select who divinates next (`PassConduit`).
    /// Skipped automatically in solo (1-player) sessions.
    AwaitingPassConduit,
    /// All 10 cards resolved with `round_score > 0`. Ready for `start_next_round()`.
    RoundComplete,
    /// A round ended with `round_score <= 0`, invoking a Pandemonium Matrix demon
    /// and sealing the Aeon's `OracleRecord`.
    AeonConcluded,
}

/// State of one of the five Atlantean Cross stations during a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationSlot {
    pub station: StationId,
    pub set1_card: Option<Card>,
    pub paired_set2_card: Option<Card>,
    /// Positive `|a - b|` score if paired.
    pub pair_score: Option<i32>,
    /// Populated when a 9-sum Numogram Syzygy is formed (Subdecadence pairs).
    pub syzygy: Option<SyzygySnapshot>,
}

impl StationSlot {
    pub const fn empty(station: StationId) -> Self {
        Self {
            station,
            set1_card: None,
            paired_set2_card: None,
            pair_score: None,
            syzygy: None,
        }
    }

    /// Returns `true` if this station holds a Set-1 card that has not yet been paired.
    pub const fn is_available_for_pair(&self) -> bool {
        self.set1_card.is_some() && self.paired_set2_card.is_none()
    }
}

/// A Set-2 card that did not pair with any available Set-1 station (incurs no negative score).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnmatchedSet2Card {
    pub card: Card,
    pub channeled_by: PlayerId,
    /// 1-based Set-2 reveal order (`1..=5`).
    pub order: u8,
}

/// Complete breakdown of a finished 10-card round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSummary {
    pub round_number: u32,
    pub stations: [StationSlot; 5],
    pub unmatched_set2: Vec<UnmatchedSet2Card>,
    /// Sum of `+|a - b|` across all paired stations.
    pub pairs_score: i32,
    /// Sum of `-raw_value` across all unpaired Set-1 stations (`<= 0`).
    pub unpaired_penalty: i32,
    /// Net round score (`pairs_score + unpaired_penalty`).
    pub round_score: i32,
    /// Invoked Pandemonium Matrix demon when `round_score <= 0`.
    pub invoked_demon: Option<DemonSnapshot>,
}

/// Final divinatory record produced when an Aeon concludes (`round_score <= 0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OracleRecord {
    pub aeon_number: u32,
    pub mode: GameMode,
    /// Number of positive rounds completed before the terminating round.
    pub rounds_survived: u32,
    /// Total rounds played in this Aeon (including the terminating round).
    pub total_rounds: u32,
    /// Cumulative positive Angelic Index accrued during the Aeon.
    pub final_angelic_index: u32,
    /// AOE-Angelogy / Decamantic readout for `final_angelic_index`.
    pub angelic_readout: AngelicReadout,
    /// Score of the terminating round (`<= 0`).
    pub terminating_round_score: i32,
    /// Pandemonium Matrix demon invoked at `mesh = (-terminating_round_score).clamp(0, 44)`.
    pub invoked_demon: DemonSnapshot,
    /// `true` when `terminating_round_score == 0` (Mesh-00 Lurgo: termination without loss).
    pub termination_without_loss: bool,
    pub round_history: Vec<RoundSummary>,
    pub participants: Vec<PlayerInfo>,
}

/// Structured error returned for invalid actions or phase violations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameError {
    InvalidPhase { expected: &'static str },
    NoPlayers,
    UnknownPlayer(PlayerId),
    PlayerDisconnected(PlayerId),
    NotActivePlayer { active: Option<PlayerId> },
    InvalidStationChoice(StationId),
    EmptyDeck,
    InvalidName,
}

impl GameError {
    pub const fn code(&self) -> &'static str {
        match self {
            GameError::InvalidPhase { .. } => "INVALID_PHASE",
            GameError::NoPlayers => "NO_PLAYERS",
            GameError::UnknownPlayer(_) => "UNKNOWN_PLAYER",
            GameError::PlayerDisconnected(_) => "PLAYER_DISCONNECTED",
            GameError::NotActivePlayer { .. } => "NOT_ACTIVE_PLAYER",
            GameError::InvalidStationChoice(_) => "INVALID_STATION_CHOICE",
            GameError::EmptyDeck => "EMPTY_DECK",
            GameError::InvalidName => "INVALID_NAME",
        }
    }
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameError::InvalidPhase { expected } => {
                write!(f, "action not allowed in current phase (expected {expected})")
            }
            GameError::NoPlayers => write!(f, "at least one connected player is required"),
            GameError::UnknownPlayer(id) => write!(f, "unknown player '{id}'"),
            GameError::PlayerDisconnected(id) => write!(f, "player '{id}' is disconnected"),
            GameError::NotActivePlayer { active } => match active {
                Some(id) => write!(f, "not the active player (active: '{id}')"),
                None => write!(f, "no active player"),
            },
            GameError::InvalidStationChoice(st) => {
                write!(f, "station {} is not a valid pairing target", st.number())
            }
            GameError::EmptyDeck => write!(f, "deck has no remaining cards"),
            GameError::InvalidName => write!(f, "player name cannot be empty"),
        }
    }
}

impl std::error::Error for GameError {}

/// Authoritative pure-Rust multiplayer ritual state machine for Decadence & Subdecadence.
#[derive(Debug, Clone)]
pub struct GameEngine {
    session_id: String,
    config: GameConfig,
    rng: SeededRng,
    mode: GameMode,
    phase: GamePhase,
    aeon_number: u32,
    round_number: u32,
    aeon_angelic_index: u32,
    players: Vec<PlayerInfo>,
    active_player_id: Option<PlayerId>,
    channeling: Option<ChannelingState>,
    deck: Deck,
    cards_channeled_in_round: u8,
    stations: [StationSlot; 5],
    unmatched_set2: Vec<UnmatchedSet2Card>,
    round_history: Vec<RoundSummary>,
    last_round_summary: Option<RoundSummary>,
    oracle_record: Option<OracleRecord>,
}

impl GameEngine {
    /// Create a new ritual session in `GamePhase::Lobby`.
    pub fn new(session_id: impl Into<String>, seed: u64) -> Self {
        Self::with_config(session_id, seed, GameConfig::default())
    }

    /// Create a new ritual session with explicit `GameConfig`.
    pub fn with_config(session_id: impl Into<String>, seed: u64, config: GameConfig) -> Self {
        let mode = GameMode::Decadence;
        Self {
            session_id: session_id.into(),
            config,
            rng: SeededRng::new(seed),
            mode,
            phase: GamePhase::Lobby,
            aeon_number: 0,
            round_number: 0,
            aeon_angelic_index: 0,
            players: Vec::new(),
            active_player_id: None,
            channeling: None,
            deck: Deck::canonical(mode),
            cards_channeled_in_round: 0,
            stations: Self::empty_stations(),
            unmatched_set2: Vec::new(),
            round_history: Vec::new(),
            last_round_summary: None,
            oracle_record: None,
        }
    }

    const fn empty_stations() -> [StationSlot; 5] {
        [
            StationSlot::empty(StationId::MemoriesAndDreams),
            StationSlot::empty(StationId::CreativePower),
            StationSlot::empty(StationId::DestructivePower),
            StationSlot::empty(StationId::FarFuture),
            StationSlot::empty(StationId::DeepPast),
        ]
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn config(&self) -> GameConfig {
        self.config
    }

    pub fn set_config(&mut self, config: GameConfig) {
        self.config = config;
    }

    pub fn mode(&self) -> GameMode {
        self.mode
    }

    pub fn phase(&self) -> &GamePhase {
        &self.phase
    }

    pub fn aeon_number(&self) -> u32 {
        self.aeon_number
    }

    pub fn round_number(&self) -> u32 {
        self.round_number
    }

    pub fn aeon_angelic_index(&self) -> u32 {
        self.aeon_angelic_index
    }

    pub fn players(&self) -> &[PlayerInfo] {
        &self.players
    }

    pub fn active_player_id(&self) -> Option<&str> {
        self.active_player_id.as_deref()
    }

    pub fn stations(&self) -> &[StationSlot; 5] {
        &self.stations
    }

    pub fn unmatched_set2(&self) -> &[UnmatchedSet2Card] {
        &self.unmatched_set2
    }

    pub fn oracle_record(&self) -> Option<&OracleRecord> {
        self.oracle_record.as_ref()
    }

    pub fn last_round_summary(&self) -> Option<&RoundSummary> {
        self.last_round_summary.as_ref()
    }

    /// Build a full serializable snapshot of the current game state.
    pub fn snapshot(&self) -> GameSnapshot {
        let (_, _, preview) = self.compute_round_scores();
        GameSnapshot {
            session_id: self.session_id.clone(),
            mode: self.mode,
            phase: self.phase.clone(),
            aeon_number: self.aeon_number,
            round_number: self.round_number,
            aeon_angelic_index: self.aeon_angelic_index,
            angelic_readout: angelic_readout(self.aeon_angelic_index),
            players: self.players.clone(),
            active_player_id: self.active_player_id.clone(),
            channeling: self.channeling.clone(),
            cards_channeled_in_round: self.cards_channeled_in_round,
            deck_remaining: self.deck.remaining() as u8,
            stations: self.stations.clone(),
            unmatched_set2: self.unmatched_set2.clone(),
            current_round_score_preview: preview,
            last_round_summary: self.last_round_summary.clone(),
            oracle_record: self.oracle_record.clone(),
        }
    }

    /// Select `GameMode::Decadence` or `GameMode::Subdecadence` (host action in Lobby or AeonConcluded).
    pub fn set_mode(&mut self, mode: GameMode) -> Result<Vec<GameEvent>, GameError> {
        match self.phase {
            GamePhase::Lobby | GamePhase::AeonConcluded => {
                self.mode = mode;
                Ok(vec![GameEvent::ModeChanged { mode }])
            }
            _ => Err(GameError::InvalidPhase {
                expected: "Lobby or AeonConcluded",
            }),
        }
    }

    /// Join a new player or reconnect an existing player by persistent `player_id`.
    pub fn join_player(
        &mut self,
        player_id: PlayerId,
        name: String,
        avatar: AvatarId,
    ) -> Result<Vec<GameEvent>, GameError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(GameError::InvalidName);
        }

        if let Some(existing) = self.players.iter_mut().find(|p| p.id == player_id) {
            existing.connected = true;
            existing.name = trimmed;
            existing.avatar = avatar;
            return Ok(vec![GameEvent::PlayerReconnected { player_id }]);
        }

        let info = PlayerInfo {
            id: player_id,
            name: trimmed,
            avatar,
            connected: true,
            volunteering: false,
            cards_channeled: 0,
        };
        self.players.push(info.clone());
        Ok(vec![GameEvent::PlayerJoined { player: info }])
    }

    /// Update a player's display name and/or avatar.
    pub fn update_profile(
        &mut self,
        player_id: &str,
        name: Option<String>,
        avatar: Option<AvatarId>,
    ) -> Result<Vec<GameEvent>, GameError> {
        let player = self
            .players
            .iter_mut()
            .find(|p| p.id == player_id)
            .ok_or_else(|| GameError::UnknownPlayer(player_id.to_string()))?;

        if let Some(new_name) = name {
            let trimmed = new_name.trim().to_string();
            if trimmed.is_empty() {
                return Err(GameError::InvalidName);
            }
            player.name = trimmed;
        }
        if let Some(new_avatar) = avatar {
            player.avatar = new_avatar;
        }
        Ok(vec![GameEvent::PlayerProfileUpdated {
            player: player.clone(),
        }])
    }

    /// Disconnect or remove a player. If the active player disconnects mid-Aeon,
    /// the conduit automatically transfers to the next connected player.
    pub fn leave_player(&mut self, player_id: &str) -> Result<Vec<GameEvent>, GameError> {
        let idx = self
            .players
            .iter()
            .position(|p| p.id == player_id)
            .ok_or_else(|| GameError::UnknownPlayer(player_id.to_string()))?;

        let mut events = Vec::new();
        if self.phase == GamePhase::Lobby {
            self.players.remove(idx);
            events.push(GameEvent::PlayerLeft {
                player_id: player_id.to_string(),
            });
            return Ok(events);
        }

        self.players[idx].connected = false;
        self.players[idx].volunteering = false;
        events.push(GameEvent::PlayerLeft {
            player_id: player_id.to_string(),
        });

        if self.active_player_id.as_deref() == Some(player_id) {
            self.channeling = None;
            let next = self
                .players
                .iter()
                .find(|p| p.connected)
                .map(|p| p.id.clone());
            self.active_player_id = next.clone();
            if let Some(to_player_id) = next {
                events.push(GameEvent::ConduitPassed {
                    from_player_id: player_id.to_string(),
                    to_player_id,
                });
                if self.phase == GamePhase::AwaitingPassConduit && self.connected_player_count() <= 1
                {
                    self.phase = GamePhase::AwaitingChannel;
                }
            }
        }

        Ok(events)
    }

    /// Toggle a player's volunteer pulse (signaling readiness to receive the conduit).
    pub fn pulse_volunteer(
        &mut self,
        player_id: &str,
        active: bool,
    ) -> Result<Vec<GameEvent>, GameError> {
        let player = self
            .players
            .iter_mut()
            .find(|p| p.id == player_id)
            .ok_or_else(|| GameError::UnknownPlayer(player_id.to_string()))?;
        if !player.connected {
            return Err(GameError::PlayerDisconnected(player_id.to_string()));
        }
        player.volunteering = active;
        Ok(vec![GameEvent::VolunteerPulsed {
            player_id: player_id.to_string(),
            active,
        }])
    }

    /// Host starts a new Aeon from `Lobby` or `AeonConcluded` with a freshly shuffled canonical deck.
    pub fn start_aeon(&mut self) -> Result<Vec<GameEvent>, GameError> {
        let deck = Deck::shuffled(self.mode, &mut self.rng);
        self.start_aeon_with_deck(deck)
    }

    /// Start a new Aeon using an explicit deck (useful for deterministic testing and replays).
    pub fn start_aeon_with_deck(&mut self, deck: Deck) -> Result<Vec<GameEvent>, GameError> {
        match self.phase {
            GamePhase::Lobby | GamePhase::AeonConcluded => {}
            _ => {
                return Err(GameError::InvalidPhase {
                    expected: "Lobby or AeonConcluded",
                })
            }
        }

        let starting_player_id = self
            .players
            .iter()
            .find(|p| p.connected)
            .map(|p| p.id.clone())
            .ok_or(GameError::NoPlayers)?;

        for p in &mut self.players {
            p.volunteering = false;
            p.cards_channeled = 0;
        }

        self.aeon_number += 1;
        self.round_number = 1;
        self.aeon_angelic_index = 0;
        self.active_player_id = Some(starting_player_id.clone());
        self.channeling = None;
        self.deck = deck;
        self.cards_channeled_in_round = 0;
        self.stations = Self::empty_stations();
        self.unmatched_set2.clear();
        self.round_history.clear();
        self.last_round_summary = None;
        self.oracle_record = None;
        self.phase = GamePhase::AwaitingChannel;

        Ok(vec![
            GameEvent::AeonStarted {
                aeon_number: self.aeon_number,
                mode: self.mode,
                starting_player_id: starting_player_id.clone(),
            },
            GameEvent::RoundStarted {
                round_number: self.round_number,
                active_player_id: starting_player_id,
            },
        ])
    }

    /// Host advances to the next round in the same Aeon after a positive round (`RoundComplete`).
    pub fn start_next_round(&mut self) -> Result<Vec<GameEvent>, GameError> {
        let deck = Deck::shuffled(self.mode, &mut self.rng);
        self.start_next_round_with_deck(deck)
    }

    /// Advance to the next round in the same Aeon with an explicit deck.
    pub fn start_next_round_with_deck(&mut self, deck: Deck) -> Result<Vec<GameEvent>, GameError> {
        if self.phase != GamePhase::RoundComplete {
            return Err(GameError::InvalidPhase {
                expected: "RoundComplete",
            });
        }

        let active_id = self
            .active_player_id
            .as_ref()
            .filter(|id| self.is_player_connected(id))
            .cloned()
            .or_else(|| {
                self.players
                    .iter()
                    .find(|p| p.connected)
                    .map(|p| p.id.clone())
            })
            .ok_or(GameError::NoPlayers)?;

        for p in &mut self.players {
            p.volunteering = false;
        }

        self.round_number += 1;
        self.active_player_id = Some(active_id.clone());
        self.channeling = None;
        self.deck = deck;
        self.cards_channeled_in_round = 0;
        self.stations = Self::empty_stations();
        self.unmatched_set2.clear();
        self.phase = GamePhase::AwaitingChannel;

        Ok(vec![GameEvent::RoundStarted {
            round_number: self.round_number,
            active_player_id: active_id,
        }])
    }

    /// Return the session to `GamePhase::Lobby` (e.g. after `AeonConcluded` or host reset).
    pub fn return_to_lobby(&mut self) -> Vec<GameEvent> {
        self.phase = GamePhase::Lobby;
        self.channeling = None;
        self.active_player_id = None;
        self.cards_channeled_in_round = 0;
        self.stations = Self::empty_stations();
        self.unmatched_set2.clear();
        self.players.retain(|p| p.connected);
        for p in &mut self.players {
            p.volunteering = false;
        }
        vec![GameEvent::ReturnedToLobby]
    }

    /// Update live channeling swipe/tilt telemetry for the active player.
    pub fn update_channel_progress(
        &mut self,
        player_id: &str,
        progress: f32,
        tilt_x: f32,
    ) -> Result<ChannelingState, GameError> {
        if self.phase != GamePhase::AwaitingChannel {
            return Err(GameError::InvalidPhase {
                expected: "AwaitingChannel",
            });
        }
        self.ensure_active_player(player_id)?;

        let state = ChannelingState {
            player_id: player_id.to_string(),
            progress: progress.clamp(0.0, 1.0),
            tilt_x: tilt_x.clamp(-1.0, 1.0),
            card_slot_index: self.cards_channeled_in_round,
        };
        self.channeling = Some(state.clone());
        Ok(state)
    }

    /// Commit the active player's channeled card (Set-1 placement or Set-2 reveal & pairing).
    pub fn commit_channel(
        &mut self,
        player_id: &str,
        station_choice: Option<StationId>,
    ) -> Result<Vec<GameEvent>, GameError> {
        if self.phase != GamePhase::AwaitingChannel {
            return Err(GameError::InvalidPhase {
                expected: "AwaitingChannel",
            });
        }
        self.ensure_active_player(player_id)?;

        let card = self.deck.draw().ok_or(GameError::EmptyDeck)?;
        self.channeling = None;

        if let Some(p) = self.players.iter_mut().find(|p| p.id == player_id) {
            p.cards_channeled += 1;
        }

        let mut events = Vec::new();

        if self.cards_channeled_in_round < 5 {
            // Set-1: populate Stations 1..=5 face up in canonical Atlantean Cross order.
            let idx = self.cards_channeled_in_round as usize;
            let station = StationId::from_index(idx).expect("idx in 0..5");
            self.stations[idx].set1_card = Some(card);
            self.cards_channeled_in_round += 1;
            events.push(GameEvent::Set1CardPlaced {
                player_id: player_id.to_string(),
                station,
                card,
            });
            self.finish_card_turn(&mut events);
            return Ok(events);
        }

        // Set-2: reveal card and attempt to pair with an available Set-1 station.
        let order = self.cards_channeled_in_round - 4; // 1..=5
        events.push(GameEvent::Set2CardRevealed {
            player_id: player_id.to_string(),
            card,
            order,
        });

        let candidates = self.matching_stations_for(card);
        match candidates.len() {
            0 => {
                self.unmatched_set2.push(UnmatchedSet2Card {
                    card,
                    channeled_by: player_id.to_string(),
                    order,
                });
                self.cards_channeled_in_round += 1;
                events.push(GameEvent::Set2CardUnmatched {
                    player_id: player_id.to_string(),
                    card,
                });
                self.finish_card_turn(&mut events);
            }
            1 => {
                let target = candidates[0];
                if let Some(choice) = station_choice {
                    if choice != target {
                        return Err(GameError::InvalidStationChoice(choice));
                    }
                }
                self.apply_pair(player_id, target, card, &mut events);
                self.cards_channeled_in_round += 1;
                self.finish_card_turn(&mut events);
            }
            _ => {
                let default_station = candidates[0];
                if let Some(choice) = station_choice {
                    if !candidates.contains(&choice) {
                        return Err(GameError::InvalidStationChoice(choice));
                    }
                    self.apply_pair(player_id, choice, card, &mut events);
                    self.cards_channeled_in_round += 1;
                    self.finish_card_turn(&mut events);
                } else if !self.config.prompt_on_ambiguous_pair {
                    self.apply_pair(player_id, default_station, card, &mut events);
                    self.cards_channeled_in_round += 1;
                    self.finish_card_turn(&mut events);
                } else {
                    self.phase = GamePhase::AwaitingStationChoice {
                        card,
                        candidates: candidates.clone(),
                        default_station,
                    };
                    events.push(GameEvent::StationChoiceRequired {
                        player_id: player_id.to_string(),
                        card,
                        candidates,
                        default_station,
                    });
                }
            }
        }

        Ok(events)
    }

    /// Resolve an ambiguous Set-2 pairing when in `GamePhase::AwaitingStationChoice`.
    /// Passing `None` accepts the deterministic `default_station`.
    pub fn choose_station(
        &mut self,
        player_id: &str,
        station: Option<StationId>,
    ) -> Result<Vec<GameEvent>, GameError> {
        self.ensure_active_player(player_id)?;

        let (card, candidates, default_station) = match &self.phase {
            GamePhase::AwaitingStationChoice {
                card,
                candidates,
                default_station,
            } => (*card, candidates.clone(), *default_station),
            _ => {
                return Err(GameError::InvalidPhase {
                    expected: "AwaitingStationChoice",
                })
            }
        };

        let chosen = station.unwrap_or(default_station);
        if !candidates.contains(&chosen) {
            return Err(GameError::InvalidStationChoice(chosen));
        }

        let mut events = Vec::new();
        self.apply_pair(player_id, chosen, card, &mut events);
        self.cards_channeled_in_round += 1;
        self.finish_card_turn(&mut events);
        Ok(events)
    }

    /// Active player passes the divination conduit to `next_player_id` after channeling a card.
    pub fn pass_conduit(
        &mut self,
        player_id: &str,
        next_player_id: PlayerId,
    ) -> Result<Vec<GameEvent>, GameError> {
        if self.phase != GamePhase::AwaitingPassConduit {
            return Err(GameError::InvalidPhase {
                expected: "AwaitingPassConduit",
            });
        }
        self.ensure_active_player(player_id)?;

        let target = self
            .players
            .iter()
            .find(|p| p.id == next_player_id)
            .ok_or_else(|| GameError::UnknownPlayer(next_player_id.clone()))?;
        if !target.connected {
            return Err(GameError::PlayerDisconnected(next_player_id));
        }

        for p in &mut self.players {
            p.volunteering = false;
        }

        self.active_player_id = Some(next_player_id.clone());
        self.phase = GamePhase::AwaitingChannel;

        Ok(vec![GameEvent::ConduitPassed {
            from_player_id: player_id.to_string(),
            to_player_id: next_player_id,
        }])
    }

    /// Convenience dispatcher for handling a `ClientMsg` from a connected phone.
    /// Returns `(events, optional_channeling_update)`.
    pub fn handle_client_msg(
        &mut self,
        sender_id: &str,
        msg: ClientMsg,
    ) -> Result<(Vec<GameEvent>, Option<ChannelingState>), GameError> {
        match msg {
            ClientMsg::Join {
                player_id,
                name,
                avatar,
            } => Ok((self.join_player(player_id, name, avatar)?, None)),
            ClientMsg::UpdateProfile { name, avatar } => {
                Ok((self.update_profile(sender_id, name, avatar)?, None))
            }
            ClientMsg::Leave => Ok((self.leave_player(sender_id)?, None)),
            ClientMsg::ChannelProgress { progress, tilt_x } => {
                let state = self.update_channel_progress(sender_id, progress, tilt_x)?;
                Ok((Vec::new(), Some(state)))
            }
            ClientMsg::CommitChannel { station_choice } => {
                Ok((self.commit_channel(sender_id, station_choice)?, None))
            }
            ClientMsg::ChooseStation { station } => {
                Ok((self.choose_station(sender_id, station)?, None))
            }
            ClientMsg::PassConduit { next_player_id } => {
                Ok((self.pass_conduit(sender_id, next_player_id)?, None))
            }
            ClientMsg::PulseVolunteer { active } => {
                Ok((self.pulse_volunteer(sender_id, active)?, None))
            }
            ClientMsg::Ping { .. } => Ok((Vec::new(), None)),
        }
    }

    fn matching_stations_for(&self, set2_card: Card) -> Vec<StationId> {
        self.stations
            .iter()
            .filter_map(|slot| {
                if slot.is_available_for_pair() {
                    let s1 = slot.set1_card?;
                    if s1.pairs_with(set2_card, self.mode) {
                        return Some(slot.station);
                    }
                }
                None
            })
            .collect()
    }

    fn apply_pair(
        &mut self,
        player_id: &str,
        station: StationId,
        set2_card: Card,
        events: &mut Vec<GameEvent>,
    ) {
        let slot = &mut self.stations[station.index()];
        let set1_card = slot.set1_card.expect("station must hold a Set-1 card");
        let score = set1_card.pair_score(set2_card);
        let syzygy = if self.mode == GameMode::Subdecadence {
            syzygy_for_pair(set1_card.value(), set2_card.value()).map(|s| s.to_snapshot())
        } else {
            None
        };

        slot.paired_set2_card = Some(set2_card);
        slot.pair_score = Some(score);
        slot.syzygy = syzygy.clone();

        events.push(GameEvent::PairFormed {
            player_id: player_id.to_string(),
            station,
            set1_card,
            set2_card,
            score,
            syzygy,
        });
    }

    fn finish_card_turn(&mut self, events: &mut Vec<GameEvent>) {
        if self.cards_channeled_in_round >= 10 {
            self.conclude_round(events);
        } else if self.connected_player_count() <= 1 {
            // Solo mode: auto-keep turn without requiring PassConduit.
            self.phase = GamePhase::AwaitingChannel;
        } else {
            self.phase = GamePhase::AwaitingPassConduit;
        }
    }

    fn conclude_round(&mut self, events: &mut Vec<GameEvent>) {
        let (pairs_score, unpaired_penalty, round_score) = self.compute_round_scores();

        if round_score > 0 {
            let summary = RoundSummary {
                round_number: self.round_number,
                stations: self.stations.clone(),
                unmatched_set2: self.unmatched_set2.clone(),
                pairs_score,
                unpaired_penalty,
                round_score,
                invoked_demon: None,
            };
            self.aeon_angelic_index += round_score as u32;
            let readout = angelic_readout(self.aeon_angelic_index);
            self.round_history.push(summary.clone());
            self.last_round_summary = Some(summary.clone());
            self.phase = GamePhase::RoundComplete;

            events.push(GameEvent::RoundSucceeded {
                summary,
                new_angelic_index: self.aeon_angelic_index,
                angelic_readout: readout,
            });
        } else {
            let demon = invoke_for_score(round_score).to_snapshot();
            let summary = RoundSummary {
                round_number: self.round_number,
                stations: self.stations.clone(),
                unmatched_set2: self.unmatched_set2.clone(),
                pairs_score,
                unpaired_penalty,
                round_score,
                invoked_demon: Some(demon.clone()),
            };
            self.round_history.push(summary.clone());
            self.last_round_summary = Some(summary);

            let record = OracleRecord {
                aeon_number: self.aeon_number,
                mode: self.mode,
                rounds_survived: self.round_number.saturating_sub(1),
                total_rounds: self.round_number,
                final_angelic_index: self.aeon_angelic_index,
                angelic_readout: angelic_readout(self.aeon_angelic_index),
                terminating_round_score: round_score,
                invoked_demon: demon,
                termination_without_loss: round_score == 0,
                round_history: self.round_history.clone(),
                participants: self.players.clone(),
            };
            self.oracle_record = Some(record.clone());
            self.phase = GamePhase::AeonConcluded;

            events.push(GameEvent::AeonConcluded { record });
        }
    }

    /// Returns `(pairs_score, unpaired_penalty, net_round_score)`.
    /// Unmatched Set-2 cards never score negatively.
    fn compute_round_scores(&self) -> (i32, i32, i32) {
        let mut pairs_score = 0i32;
        let mut unpaired_penalty = 0i32;
        for slot in &self.stations {
            if let Some(score) = slot.pair_score {
                pairs_score += score;
            } else if let Some(s1) = slot.set1_card {
                unpaired_penalty -= s1.value() as i32;
            }
        }
        (pairs_score, unpaired_penalty, pairs_score + unpaired_penalty)
    }

    fn connected_player_count(&self) -> usize {
        self.players.iter().filter(|p| p.connected).count()
    }

    fn is_player_connected(&self, player_id: &str) -> bool {
        self.players
            .iter()
            .any(|p| p.id == player_id && p.connected)
    }

    fn ensure_active_player(&self, player_id: &str) -> Result<(), GameError> {
        if self.active_player_id.as_deref() == Some(player_id) {
            Ok(())
        } else {
            Err(GameError::NotActivePlayer {
                active: self.active_player_id.clone(),
            })
        }
    }
}
