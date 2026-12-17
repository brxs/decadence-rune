//! `decadence-core`: Canonical CCRU Decadence & Subdecadence card game,
//! Atlantean Cross & Numogram Syzygies, 45-demon Pandemonium Matrix,
//! AOE-Angelogy readouts, multiplayer ritual state machine, and wire protocol.

pub mod deck;
pub mod game;
pub mod lore;
pub mod pandemonium;
pub mod protocol;
pub mod rng;

pub use deck::{Card, Deck, GameMode, Rank, Suit};
pub use game::{
    GameConfig, GameEngine, GameError, GamePhase, OracleRecord, RoundSummary, StationSlot,
    UnmatchedSet2Card,
};
pub use lore::{
    syzygy_for_pair, StationId, StationInfo, Syzygy, SyzygySnapshot, ATLANTEAN_CROSS,
    NUMOGRAM_SYZYGIES,
};
pub use pandemonium::{
    angelic_readout, demon_by_mesh, demon_by_net_span, invoke_for_score, AngelicReadout, Demon,
    DemonClass, DemonSnapshot, PANDEMONIUM_MATRIX,
};
pub use protocol::{
    AvatarId, ChannelingState, ClientMsg, GameEvent, GameSnapshot, HostMsg, PlayerId, PlayerInfo,
};
pub use rng::SeededRng;
