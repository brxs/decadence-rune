use serde::{Deserialize, Serialize};

use crate::deck::{Card, GameMode};
use crate::game::{GamePhase, OracleRecord, RoundSummary, StationSlot, UnmatchedSet2Card};
use crate::lore::{StationId, SyzygySnapshot};
use crate::pandemonium::AngelicReadout;

/// Persistent player identifier across reconnects and rounds.
pub type PlayerId = String;

/// The six canonical cybernetic-occult ritual avatars (`0..=5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum AvatarId {
    HangedNode = 0,
    AstrolabeGyro = 1,
    OpticPyramid = 2,
    DualHelixSig = 3,
    SplitCapacitor = 4,
    OwlDroneRadar = 5,
}

impl AvatarId {
    pub const ALL: [AvatarId; 6] = [
        AvatarId::HangedNode,
        AvatarId::AstrolabeGyro,
        AvatarId::OpticPyramid,
        AvatarId::DualHelixSig,
        AvatarId::SplitCapacitor,
        AvatarId::OwlDroneRadar,
    ];

    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(AvatarId::HangedNode),
            1 => Some(AvatarId::AstrolabeGyro),
            2 => Some(AvatarId::OpticPyramid),
            3 => Some(AvatarId::DualHelixSig),
            4 => Some(AvatarId::SplitCapacitor),
            5 => Some(AvatarId::OwlDroneRadar),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            AvatarId::HangedNode => "Hanged Node",
            AvatarId::AstrolabeGyro => "Astrolabe Gyro",
            AvatarId::OpticPyramid => "Optic Pyramid",
            AvatarId::DualHelixSig => "Dual-Helix Sigil",
            AvatarId::SplitCapacitor => "Split Capacitor",
            AvatarId::OwlDroneRadar => "Owl-Drone Radar",
        }
    }
}

/// Connected or historical participant in a ritual session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub id: PlayerId,
    pub name: String,
    pub avatar: AvatarId,
    pub connected: bool,
    pub volunteering: bool,
    pub cards_channeled: u32,
}

/// Live channeling gesture telemetry streamed from the active player's phone to the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelingState {
    pub player_id: PlayerId,
    /// Normalized swipe / channel progress in `0.0..=1.0`.
    pub progress: f32,
    /// Normalized horizontal tilt / lateral bias in `-1.0..=1.0`.
    pub tilt_x: f32,
    /// Zero-based index of the card being channeled in this 10-card round (`0..10`).
    pub card_slot_index: u8,
}

/// Wire messages sent from a Phone client to the Host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMsg {
    /// Join or reconnect to the ritual session with a persistent `player_id`.
    Join {
        player_id: PlayerId,
        name: String,
        avatar: AvatarId,
    },
    /// Update player display name or avatar.
    UpdateProfile {
        name: Option<String>,
        avatar: Option<AvatarId>,
    },
    /// Voluntarily leave the session.
    Leave,
    /// Stream live swipe/tilt telemetry while channeling a card.
    ChannelProgress { progress: f32, tilt_x: f32 },
    /// Complete the swipe and commit the channeled card.
    /// Optional `station_choice` pre-selects a Set-1 station if a Set-2 card has multiple matches.
    CommitChannel { station_choice: Option<StationId> },
    /// Resolve an ambiguous Set-2 match when the engine is in `AwaitingStationChoice`.
    /// Passing `None` accepts the deterministic default station.
    ChooseStation { station: Option<StationId> },
    /// Select who divinates the next card after channeling.
    PassConduit { next_player_id: PlayerId },
    /// Signal willingness (or cancel willingness) to receive the conduit next.
    PulseVolunteer { active: bool },
    /// Latency / keepalive probe.
    Ping { seq: u64 },
}

/// Wire messages sent from the Host to Phone client(s).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum HostMsg {
    /// Initial handshake acknowledging a `ClientMsg::Join` with full state snapshot.
    Welcome {
        session_id: String,
        your_player_id: PlayerId,
        snapshot: GameSnapshot,
    },
    /// Full authoritative state snapshot (sent on transitions or reconnects).
    Snapshot(GameSnapshot),
    /// Discrete ritual event for 3D animations, audio cues, and UI notifications.
    Event(GameEvent),
    /// High-frequency live channeling telemetry broadcast (lightweight).
    ChannelingUpdate(Option<ChannelingState>),
    /// Structured rejection of an invalid client action.
    Error { code: String, message: String },
    /// Response to `ClientMsg::Ping`.
    Pong { seq: u64 },
}

/// Discrete domain events emitted by `GameEngine` state transitions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum GameEvent {
    PlayerJoined {
        player: PlayerInfo,
    },
    PlayerReconnected {
        player_id: PlayerId,
    },
    PlayerProfileUpdated {
        player: PlayerInfo,
    },
    PlayerLeft {
        player_id: PlayerId,
    },
    VolunteerPulsed {
        player_id: PlayerId,
        active: bool,
    },
    ModeChanged {
        mode: GameMode,
    },
    AeonStarted {
        aeon_number: u32,
        mode: GameMode,
        starting_player_id: PlayerId,
    },
    RoundStarted {
        round_number: u32,
        active_player_id: PlayerId,
    },
    Set1CardPlaced {
        player_id: PlayerId,
        station: StationId,
        card: Card,
    },
    Set2CardRevealed {
        player_id: PlayerId,
        card: Card,
        /// 1-based Set-2 reveal order (`1..=5`).
        order: u8,
    },
    StationChoiceRequired {
        player_id: PlayerId,
        card: Card,
        candidates: Vec<StationId>,
        default_station: StationId,
    },
    PairFormed {
        player_id: PlayerId,
        station: StationId,
        set1_card: Card,
        set2_card: Card,
        score: i32,
        syzygy: Option<SyzygySnapshot>,
    },
    Set2CardUnmatched {
        player_id: PlayerId,
        card: Card,
    },
    ConduitPassed {
        from_player_id: PlayerId,
        to_player_id: PlayerId,
    },
    RoundSucceeded {
        summary: RoundSummary,
        new_angelic_index: u32,
        angelic_readout: AngelicReadout,
    },
    AeonConcluded {
        record: OracleRecord,
    },
    ReturnedToLobby,
}

/// Full serializable snapshot of the ritual table and session state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameSnapshot {
    pub session_id: String,
    pub mode: GameMode,
    pub phase: GamePhase,
    pub aeon_number: u32,
    pub round_number: u32,
    pub aeon_angelic_index: u32,
    pub angelic_readout: AngelicReadout,
    pub players: Vec<PlayerInfo>,
    pub active_player_id: Option<PlayerId>,
    pub channeling: Option<ChannelingState>,
    /// Number of cards fully resolved in the current round (`0..=10`).
    pub cards_channeled_in_round: u8,
    /// Number of cards remaining in the canonical deck for this round.
    pub deck_remaining: u8,
    pub stations: [StationSlot; 5],
    pub unmatched_set2: Vec<UnmatchedSet2Card>,
    /// Live preview of the current round score (`pairs_score + current unpaired Set-1 penalties`).
    pub current_round_score_preview: i32,
    pub last_round_summary: Option<RoundSummary>,
    pub oracle_record: Option<OracleRecord>,
}
