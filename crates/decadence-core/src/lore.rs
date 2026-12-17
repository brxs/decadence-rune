use serde::{Deserialize, Serialize};

/// The five canonical stations of the Atlantean Cross in exact ritual order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum StationId {
    /// Station 1 (+9, Upper-South): Memories & Dreams — Domain of Nunnil Ixor.
    MemoriesAndDreams = 1,
    /// Station 2 (+8, East): Creative Power — Domain of Domu Loguhn.
    CreativePower = 2,
    /// Station 3 (+7, West): Destructive Power — Domain of Hummpa Taddum.
    DestructivePower = 3,
    /// Station 4 (+6, North): Far Future — Domain of Sattar Trixus.
    FarFuture = 4,
    /// Station 5 (+5, Deep-South): Deep Past — Domain of Metaka Metaka.
    DeepPast = 5,
}

impl StationId {
    pub const ALL: [StationId; 5] = [
        StationId::MemoriesAndDreams,
        StationId::CreativePower,
        StationId::DestructivePower,
        StationId::FarFuture,
        StationId::DeepPast,
    ];

    /// 1-based canonical station number (`1..=5`).
    pub const fn number(self) -> u8 {
        self as u8
    }

    /// 0-based array index (`0..5`).
    pub const fn index(self) -> usize {
        (self as usize) - 1
    }

    /// Construct from a 0-based index (`0..5`).
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(StationId::MemoriesAndDreams),
            1 => Some(StationId::CreativePower),
            2 => Some(StationId::DestructivePower),
            3 => Some(StationId::FarFuture),
            4 => Some(StationId::DeepPast),
            _ => None,
        }
    }

    /// Construct from a 1-based station number (`1..=5`).
    pub const fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(StationId::MemoriesAndDreams),
            2 => Some(StationId::CreativePower),
            3 => Some(StationId::DestructivePower),
            4 => Some(StationId::FarFuture),
            5 => Some(StationId::DeepPast),
            _ => None,
        }
    }

    /// Look up the canonical Atlantean Cross metadata for this station.
    pub const fn info(self) -> &'static StationInfo {
        &ATLANTEAN_CROSS[self.index()]
    }
}

/// Static canonical lore for one station of the Atlantean Cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StationInfo {
    pub id: StationId,
    /// Canonical decamantic charge (`+9`, `+8`, `+7`, `+6`, `+5`).
    pub charge: i8,
    pub direction: &'static str,
    pub name: &'static str,
    pub domain_lord: &'static str,
}

/// Canonical five-station Atlantean Cross in exact ritual dealing order.
pub const ATLANTEAN_CROSS: [StationInfo; 5] = [
    StationInfo {
        id: StationId::MemoriesAndDreams,
        charge: 9,
        direction: "Upper-South",
        name: "Memories & Dreams",
        domain_lord: "Nunnil Ixor",
    },
    StationInfo {
        id: StationId::CreativePower,
        charge: 8,
        direction: "East",
        name: "Creative Power",
        domain_lord: "Domu Loguhn",
    },
    StationInfo {
        id: StationId::DestructivePower,
        charge: 7,
        direction: "West",
        name: "Destructive Power",
        domain_lord: "Hummpa Taddum",
    },
    StationInfo {
        id: StationId::FarFuture,
        charge: 6,
        direction: "North",
        name: "Far Future",
        domain_lord: "Sattar Trixus",
    },
    StationInfo {
        id: StationId::DeepPast,
        charge: 5,
        direction: "Deep-South",
        name: "Deep Past",
        domain_lord: "Metaka Metaka",
    },
];

/// Static CCRU Numogram Syzygy definition (9-sum pairs used in Subdecadence).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Syzygy {
    pub high: u8,
    pub low: u8,
    pub name: &'static str,
    pub current: &'static str,
    pub target_zone: u8,
    pub diff: u8,
    pub mesh: u8,
}

impl Syzygy {
    /// Convert to an owned, serde-friendly snapshot.
    pub fn to_snapshot(&self) -> SyzygySnapshot {
        SyzygySnapshot {
            high: self.high,
            low: self.low,
            name: self.name.to_string(),
            current: self.current.to_string(),
            target_zone: self.target_zone,
            diff: self.diff,
            mesh: self.mesh,
        }
    }
}

/// Serializable owned representation of a Numogram Syzygy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyzygySnapshot {
    pub high: u8,
    pub low: u8,
    pub name: String,
    pub current: String,
    pub target_zone: u8,
    pub diff: u8,
    pub mesh: u8,
}

/// The five canonical CCRU Numogram Syzygies (9-sum pairs).
pub const NUMOGRAM_SYZYGIES: [Syzygy; 5] = [
    Syzygy {
        high: 9,
        low: 0,
        name: "Uttunul",
        current: "Plex",
        target_zone: 9,
        diff: 9,
        mesh: 36,
    },
    Syzygy {
        high: 8,
        low: 1,
        name: "Murrumur",
        current: "Surge",
        target_zone: 7,
        diff: 7,
        mesh: 29,
    },
    Syzygy {
        high: 7,
        low: 2,
        name: "Oddubb",
        current: "Hold",
        target_zone: 5,
        diff: 5,
        mesh: 23,
    },
    Syzygy {
        high: 6,
        low: 3,
        name: "Djynxx",
        current: "Warp",
        target_zone: 3,
        diff: 3,
        mesh: 18,
    },
    Syzygy {
        high: 5,
        low: 4,
        name: "Katak",
        current: "Sink",
        target_zone: 1,
        diff: 1,
        mesh: 14,
    },
];

/// Look up the Numogram Syzygy for a pair of card values `(a, b)` summing to 9.
pub fn syzygy_for_pair(a: u8, b: u8) -> Option<&'static Syzygy> {
    if a + b != 9 {
        return None;
    }
    let (high, low) = if a >= b { (a, b) } else { (b, a) };
    NUMOGRAM_SYZYGIES
        .iter()
        .find(|s| s.high == high && s.low == low)
}
