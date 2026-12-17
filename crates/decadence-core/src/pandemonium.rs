use serde::{Deserialize, Serialize};

/// Canonical CCRU Pandemonium Matrix demon classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DemonClass {
    /// Connects one Time-Circuit zone (`{1,2,4,5,7,8}`) with one Outer/Warp/Plex zone (`{0,3,6,9}`).
    Amphidemon,
    /// Connects two Time-Circuit zones (`{1,2,4,5,7,8}`) whose sum is not 9.
    CyclicChronodemon,
    /// Connects two Time-Circuit zones summing to 9 (`5::4`, `7::2`, `8::1`).
    SyzygeticChronodemon,
    /// Connects two Outer/Warp/Plex zones (`{0,3,6,9}`) whose sum is not 9.
    ChaoticXenodemon,
    /// Connects two Outer/Warp/Plex zones summing to 9 (`6::3`, `9::0`).
    SyzygeticXenodemon,
}

impl DemonClass {
    pub const fn label(self) -> &'static str {
        match self {
            DemonClass::Amphidemon => "Amphidemon",
            DemonClass::CyclicChronodemon => "Cyclic Chronodemon",
            DemonClass::SyzygeticChronodemon => "Syzygetic Chronodemon",
            DemonClass::ChaoticXenodemon => "Chaotic Xenodemon",
            DemonClass::SyzygeticXenodemon => "Syzygetic Xenodemon",
        }
    }
}

/// Static canonical entry in the 45-demon CCRU Pandemonium Matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demon {
    /// Mesh serial number (`0..=44`).
    pub mesh: u8,
    /// Canonical Lemurian demon name.
    pub name: &'static str,
    /// Descending Numogram net-span `(high, low)` with `0 <= low < high <= 9`.
    pub net_span: (u8, u8),
    /// Canonical CCRU title / domain.
    pub title: &'static str,
    /// Pandemonium Matrix classification.
    pub class: DemonClass,
}

impl Demon {
    /// Formatted mesh serial, e.g. `"Mesh-00"` .. `"Mesh-44"`.
    pub fn mesh_code(&self) -> String {
        format!("Mesh-{:02}", self.mesh)
    }

    /// Formatted net-span, e.g. `"1::0"` .. `"9::8"`.
    pub fn net_span_label(&self) -> String {
        format!("{}::{}", self.net_span.0, self.net_span.1)
    }

    /// Returns `true` if this demon anchors one of the 5 Numogram Syzygies (`high + low == 9`).
    pub const fn is_syzygy(&self) -> bool {
        self.net_span.0 + self.net_span.1 == 9
    }

    /// Convert to an owned, serde-friendly snapshot.
    pub fn to_snapshot(&self) -> DemonSnapshot {
        DemonSnapshot {
            mesh: self.mesh,
            mesh_code: self.mesh_code(),
            name: self.name.to_string(),
            net_span: self.net_span,
            net_span_label: self.net_span_label(),
            title: self.title.to_string(),
            class: self.class,
            class_label: self.class.label().to_string(),
        }
    }
}

/// Serializable owned representation of an invoked Pandemonium Matrix demon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemonSnapshot {
    pub mesh: u8,
    pub mesh_code: String,
    pub name: String,
    pub net_span: (u8, u8),
    pub net_span_label: String,
    pub title: String,
    pub class: DemonClass,
    pub class_label: String,
}

/// The complete canonical 45-demon CCRU Pandemonium Matrix (`Mesh-00` through `Mesh-44`).
pub const PANDEMONIUM_MATRIX: [Demon; 45] = [
    // Phase 1
    Demon {
        mesh: 0,
        name: "Lurgo",
        net_span: (1, 0),
        title: "Initiator (Termination Without Loss)",
        class: DemonClass::Amphidemon,
    },
    // Phase 2
    Demon {
        mesh: 1,
        name: "Duoddod",
        net_span: (2, 0),
        title: "Duplicitous Redoubler",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 2,
        name: "Doogu",
        net_span: (2, 1),
        title: "Original-Schism (The Blob)",
        class: DemonClass::CyclicChronodemon,
    },
    // Phase 3
    Demon {
        mesh: 3,
        name: "Ixix",
        net_span: (3, 0),
        title: "Abductor (Yix)",
        class: DemonClass::ChaoticXenodemon,
    },
    Demon {
        mesh: 4,
        name: "Ixigool",
        net_span: (3, 1),
        title: "Over-Ghoul (Djinn of the Magi)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 5,
        name: "Ixidod",
        net_span: (3, 2),
        title: "The Zombie-Maker (King Sid)",
        class: DemonClass::Amphidemon,
    },
    // Phase 4
    Demon {
        mesh: 6,
        name: "Krako",
        net_span: (4, 0),
        title: "The Croaking Curse (Karak-oa)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 7,
        name: "Sukugool",
        net_span: (4, 1),
        title: "The Sucking-Ghoul (Deluge & Implosion)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 8,
        name: "Skoodu",
        net_span: (4, 2),
        title: "The Fashioner (Switch-Crazes)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 9,
        name: "Skarkix",
        net_span: (4, 3),
        title: "Buzz-Cutter (Anti-Evolution)",
        class: DemonClass::Amphidemon,
    },
    // Phase 5
    Demon {
        mesh: 10,
        name: "Tokhatto",
        net_span: (5, 0),
        title: "Angel of the Cards (Talismania)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 11,
        name: "Tukkamu",
        net_span: (5, 1),
        title: "Lord of Pathogenesis",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 12,
        name: "Kuttadid",
        net_span: (5, 2),
        title: "Ticking Machines (Precarious States)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 13,
        name: "Tikkitix",
        net_span: (5, 3),
        title: "Clicking Menaces (Vertical Delirium)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 14,
        name: "Katak",
        net_span: (5, 4),
        title: "The Desolator (Sink Syzygy)",
        class: DemonClass::SyzygeticChronodemon,
    },
    // Phase 6
    Demon {
        mesh: 15,
        name: "Tchu",
        net_span: (6, 0),
        title: "Ultimate Outsideness",
        class: DemonClass::ChaoticXenodemon,
    },
    Demon {
        mesh: 16,
        name: "Djungo",
        net_span: (6, 1),
        title: "The Infiltrator (Subtle Involvements)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 17,
        name: "Djuddha",
        net_span: (6, 2),
        title: "Artificial Turbulence (Decentred Threat)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 18,
        name: "Djynxx",
        net_span: (6, 3),
        title: "The Child-Stealer (Warp Syzygy)",
        class: DemonClass::SyzygeticXenodemon,
    },
    Demon {
        mesh: 19,
        name: "Tchakki",
        net_span: (6, 4),
        title: "Lord of Combustion (Bag of Tricks)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 20,
        name: "Tchattuk",
        net_span: (6, 5),
        title: "The Unmaker (Bogeyman)",
        class: DemonClass::Amphidemon,
    },
    // Phase 7
    Demon {
        mesh: 21,
        name: "Puppo",
        net_span: (7, 0),
        title: "Larval Regression",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 22,
        name: "Bubbamu",
        net_span: (7, 1),
        title: "Lord of Relapse (Bubo)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 23,
        name: "Oddubb",
        net_span: (7, 2),
        title: "Swamp-Labyrinths (Hold Syzygy)",
        class: DemonClass::SyzygeticChronodemon,
    },
    Demon {
        mesh: 24,
        name: "Pabbakis",
        net_span: (7, 3),
        title: "Lord of Interference (Dazzle)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 25,
        name: "Ababbatok",
        net_span: (7, 4),
        title: "Suspended Decay (Cyclic Stasis)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 26,
        name: "Papatakoo",
        net_span: (7, 5),
        title: "Calendric Time (Sinking-Bell)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 27,
        name: "Bobobja",
        net_span: (7, 6),
        title: "Swarm-Lord (Burbling Dread)",
        class: DemonClass::Amphidemon,
    },
    // Phase 8
    Demon {
        mesh: 28,
        name: "Minommo",
        net_span: (8, 0),
        title: "Webmaker (Submergance)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 29,
        name: "Murrumur",
        net_span: (8, 1),
        title: "The Dream-Serpent (Surge Syzygy)",
        class: DemonClass::SyzygeticChronodemon,
    },
    Demon {
        mesh: 30,
        name: "Nammamad",
        net_span: (8, 2),
        title: "Subterranean Commerce (Mirroracle)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 31,
        name: "Mummumix",
        net_span: (8, 3),
        title: "Insidious Fog (The Mist-Crawler)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 32,
        name: "Numko",
        net_span: (8, 4),
        title: "Keeper of Old Terrors (Autochthony)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 33,
        name: "Muntuk",
        net_span: (8, 5),
        title: "Arid Seabeds (Desert Swimmer)",
        class: DemonClass::CyclicChronodemon,
    },
    Demon {
        mesh: 34,
        name: "Mommoljo",
        net_span: (8, 6),
        title: "Deep-Sea Mimicry (Abyssal Mask)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 35,
        name: "Mombbo",
        net_span: (8, 7),
        title: "Limbic Drift (Spinal Undertow)",
        class: DemonClass::CyclicChronodemon,
    },
    // Phase 9
    Demon {
        mesh: 36,
        name: "Uttunul",
        net_span: (9, 0),
        title: "Seething Void (Plex Syzygy)",
        class: DemonClass::SyzygeticXenodemon,
    },
    Demon {
        mesh: 37,
        name: "Tutagool",
        net_span: (9, 1),
        title: "The Tattered Ghoul (Punctuality)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 38,
        name: "Unnunddo",
        net_span: (9, 2),
        title: "The False Nun (Endless Uncasing)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 39,
        name: "Ununuttix",
        net_span: (9, 3),
        title: "Absolute Coincidence (Particle Clocks)",
        class: DemonClass::ChaoticXenodemon,
    },
    Demon {
        mesh: 40,
        name: "Ununak",
        net_span: (9, 4),
        title: "Blind Catastrophe (Convulsions)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 41,
        name: "Tukutu",
        net_span: (9, 5),
        title: "Buried Instinct (Subterranean Pulse)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 42,
        name: "Unnutchi",
        net_span: (9, 6),
        title: "The Abomination (Xenomorphic Breach)",
        class: DemonClass::ChaoticXenodemon,
    },
    Demon {
        mesh: 43,
        name: "Nuttubab",
        net_span: (9, 7),
        title: "The Hollow Crown (Cthelll Echo)",
        class: DemonClass::Amphidemon,
    },
    Demon {
        mesh: 44,
        name: "Ummnu",
        net_span: (9, 8),
        title: "The Last Lemur (The End Lies Within the Beginning)",
        class: DemonClass::Amphidemon,
    },
];

/// Look up a Pandemonium Matrix demon by exact mesh serial (`0..=44`).
pub const fn demon_by_mesh(mesh: u8) -> Option<&'static Demon> {
    if (mesh as usize) < PANDEMONIUM_MATRIX.len() {
        Some(&PANDEMONIUM_MATRIX[mesh as usize])
    } else {
        None
    }
}

/// Look up a Pandemonium Matrix demon by its Numogram net-span `(a, b)` (order-independent).
pub fn demon_by_net_span(a: u8, b: u8) -> Option<&'static Demon> {
    if a == b || a > 9 || b > 9 {
        return None;
    }
    let (high, low) = if a > b { (a, b) } else { (b, a) };
    let mesh = (high as usize) * ((high as usize) - 1) / 2 + (low as usize);
    PANDEMONIUM_MATRIX.get(mesh)
}

/// Invoke the Pandemonium Matrix demon for a non-positive round score (`score <= 0`).
/// Maps `mesh = (-score).clamp(0, 44)` (so `0` -> Mesh-00 Lurgo, `-44` -> Mesh-44 Ummnu).
pub fn invoke_for_score(round_score: i32) -> &'static Demon {
    let mesh = (-round_score).clamp(0, 44) as usize;
    &PANDEMONIUM_MATRIX[mesh]
}

/// AOE-Angelogy / Decamantic readout for a positive or accumulated Angelic Index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AngelicReadout {
    /// Cumulative positive Angelic Index for the Aeon.
    pub index: u32,
    /// Digital cumulation / decamantic reduction (`0` if index is 0, else `1..=9`).
    pub digital_root: u8,
    /// AOE-Angelogy order / choir designation.
    pub order: String,
    /// Decamantic resonance gloss for UI & Oracle Record display.
    pub gloss: String,
}

/// Compute the AOE-Angelogy / Decamantic readout for an Angelic Index.
pub fn angelic_readout(angelic_index: u32) -> AngelicReadout {
    if angelic_index == 0 {
        return AngelicReadout {
            index: 0,
            digital_root: 0,
            order: "Uninitiated Null".to_string(),
            gloss: "No angelic surplus yet accrued in this Aeon.".to_string(),
        };
    }

    let root = (((angelic_index - 1) % 9) + 1) as u8;
    let (order, gloss) = match angelic_index {
        1..=9 => (
            "Order I — Lesser Decamantic Spark",
            "Faint Atlantean signal emerging above the Pandemonium floor.",
        ),
        10..=24 => (
            "Order II — Harmonic Conduit",
            "Sustained decimal resonance stabilizing the five stations.",
        ),
        25..=44 => (
            "Order III — Syzygetic Choir",
            "High-amplitude coherence across the Time-Circuit.",
        ),
        45..=79 => (
            "Order IV — AOE Archon",
            "Surpassing the 45-mesh Pandemonium threshold in pure surplus.",
        ),
        80..=149 => (
            "Order V — Hyperstitional Seraph",
            "Radiant Aeon-grade mastery; the Cross sings in phase.",
        ),
        _ => (
            "Order VI — Transcendent Metatronix",
            "Limit-breaking Angelic Index beyond mortal decamantic bounds.",
        ),
    };

    AngelicReadout {
        index: angelic_index,
        digital_root: root,
        order: order.to_string(),
        gloss: gloss.to_string(),
    }
}
