use decadence_core::deck::{Card, GameMode, Rank, Suit};
use decadence_core::lore::StationId;
use decadence_core::protocol::{GameEvent, GameSnapshot};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = r#"
let worker = null;
let audioCtx = null;
let activeSources = [];
let activeUtteranceId = -1;
let nextAudioStartTime = 0;
let oracleState = "DORMANT";
let ttsPct = 0;
let ttsLabel = "KOKORO-82M // STANDBY";
let llmPct = 0;
let llmLabel = "GEMMA3-270M // STANDBY";
let progressSeq = 0;
let subtitleText = "";
let subtitleSeq = 0;

function stopSpeechAndAudio() {
  for (const s of activeSources) {
    try { s.stop(); } catch {}
  }
  activeSources = [];
  nextAudioStartTime = 0;
}

async function playPcmChunk(utteranceId, samples, sampleRate) {
  if (!samples || !samples.length) return;
  try {
    if (!audioCtx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return;
      audioCtx = new Ctx();
    }
    if (audioCtx.state === "suspended") {
      await audioCtx.resume();
    }

    // If a new utterance started, cancel previous scheduled chunks cleanly
    if (utteranceId !== activeUtteranceId) {
      stopSpeechAndAudio();
      activeUtteranceId = utteranceId;
    }

    let peak = 0;
    for (let i = 0; i < samples.length; i += 16) {
      const v = Math.abs(samples[i]);
      if (v > peak) peak = v;
    }
    if (!isFinite(peak) || peak < 1e-4) return;

    const buf = audioCtx.createBuffer(1, samples.length, sampleRate || 24000);
    buf.getChannelData(0).set(samples);

    const src = audioCtx.createBufferSource();
    src.buffer = buf;

    // Subtle archival broadcast chain: gentle highpass + warm presence + faint hall echo
    const hp = audioCtx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 110;

    const dry = audioCtx.createGain();
    dry.gain.value = 0.95;

    const delay = audioCtx.createDelay(0.5);
    delay.delayTime.value = 0.085;
    const fb = audioCtx.createGain();
    fb.gain.value = 0.16;
    const lp = audioCtx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = 2400;
    const wet = audioCtx.createGain();
    wet.gain.value = 0.14;

    src.connect(hp);
    hp.connect(dry);
    dry.connect(audioCtx.destination);

    hp.connect(delay);
    delay.connect(lp);
    lp.connect(wet);
    wet.connect(audioCtx.destination);
    lp.connect(fb);
    fb.connect(delay);

    // Gapless scheduling across streamed clauses
    const now = audioCtx.currentTime;
    const startAt = Math.max(now + 0.02, nextAudioStartTime);
    nextAudioStartTime = startAt + buf.duration;

    activeSources.push(src);
    src.onended = () => {
      activeSources = activeSources.filter((s) => s !== src);
    };
    src.start(startAt);
  } catch (err) {
    console.warn("[oracle] playPcmChunk error:", err);
  }
}

export function oracle_set_enabled(enabled) {
  if (!enabled) {
    stopSpeechAndAudio();
    if (worker) {
      try { worker.terminate(); } catch {}
      worker = null;
    }
    oracleState = "DORMANT";
    ttsPct = 0;
    ttsLabel = "KOKORO-82M // STANDBY";
    llmPct = 0;
    llmLabel = "QWEN3.5-0.8B // STANDBY";
    progressSeq++;
    subtitleText = "";
    subtitleSeq++;
    return;
  }

  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (Ctx) {
      if (!audioCtx) audioCtx = new Ctx();
      if (audioCtx.state === "suspended") audioCtx.resume().catch(() => {});
      // Play 1-sample silent buffer inside user gesture to guarantee AudioContext unlock
      const unlock = audioCtx.createBuffer(1, 1, 22050);
      const uSrc = audioCtx.createBufferSource();
      uSrc.buffer = unlock;
      uSrc.connect(audioCtx.destination);
      uSrc.start(0);
    }
  } catch {}

  if (!worker) {
    oracleState = "SUMMONING";
    ttsPct = 1;
    ttsLabel = "KOKORO-82M // BOOTING";
    llmPct = 0;
    llmLabel = "QWEN3.5-0.8B // QUEUED";
    progressSeq++;
    try {
      worker = new Worker("./oracle-worker.js", { type: "module" });
      worker.onmessage = (ev) => {
        const msg = ev.data;
        if (!msg) return;
        if (msg.type === "progress") {
          oracleState = msg.state || "SUMMONING";
          ttsPct = msg.tts_pct || 0;
          ttsLabel = msg.tts_label || ttsLabel;
          llmPct = msg.llm_pct || 0;
          llmLabel = msg.llm_label || llmLabel;
          progressSeq++;
        } else if (msg.type === "subtitle") {
          subtitleText = msg.text || "";
          subtitleSeq++;
        } else if (msg.type === "audio_chunk") {
          playPcmChunk(msg.utterance_id ?? 0, msg.samples, msg.sample_rate);
        } else if (msg.type === "audio") {
          playPcmChunk(++activeUtteranceId, msg.samples, msg.sample_rate);
        }
      };
      worker.onerror = (err) => {
        console.warn("[oracle] worker error:", err);
        oracleState = "TEXT_ONLY";
        ttsLabel = "KOKORO-82M // ERROR";
        llmLabel = "CCRU ARCHIVE // READY";
        progressSeq++;
      };
      worker.postMessage({ type: "init" });
    } catch {
      oracleState = "TEXT_ONLY";
      progressSeq++;
    }
  }
}

export function oracle_narrate(prompt, fallbackText, mode) {
  if (!worker) {
    subtitleText = fallbackText;
    subtitleSeq++;
    return;
  }
  worker.postMessage({
    type: "narrate",
    prompt,
    fallback_text: fallbackText,
    mode,
  });
}

export function oracle_state() { return oracleState; }
export function oracle_tts_pct() { return ttsPct >>> 0; }
export function oracle_tts_label() { return ttsLabel; }
export function oracle_llm_pct() { return llmPct >>> 0; }
export function oracle_llm_label() { return llmLabel; }
export function oracle_progress_seq() { return progressSeq >>> 0; }
export function oracle_subtitle() { return subtitleText; }
export function oracle_subtitle_seq() { return subtitleSeq >>> 0; }
"#)]
extern "C" {
    fn oracle_set_enabled(enabled: bool);
    fn oracle_narrate(prompt: &str, fallback_text: &str, mode: &str);
    fn oracle_state() -> String;
    fn oracle_tts_pct() -> u32;
    fn oracle_tts_label() -> String;
    fn oracle_llm_pct() -> u32;
    fn oracle_llm_label() -> String;
    fn oracle_progress_seq() -> u32;
    fn oracle_subtitle() -> String;
    fn oracle_subtitle_seq() -> u32;
}

fn spoken_card(card: Card) -> String {
    let rank = match card.rank {
        Rank::Queen => "Queen of Zero",
        Rank::Ace => "Ace",
        Rank::Two => "Two",
        Rank::Three => "Three",
        Rank::Four => "Four",
        Rank::Five => "Five",
        Rank::Six => "Six",
        Rank::Seven => "Seven",
        Rank::Eight => "Eight",
        Rank::Nine => "Nine",
    };
    let suit = match card.suit {
        Suit::Spades => "Spades",
        Suit::Hearts => "Hearts",
        Suit::Diamonds => "Diamonds",
        Suit::Clubs => "Clubs",
    };
    if card.rank == Rank::Queen {
        format!("Queen of {suit}, value zero")
    } else {
        format!("{rank} of {suit}")
    }
}

fn station_ccru_lore(station: StationId) -> &'static str {
    match station {
        StationId::MemoriesAndDreams => {
            "First Station, Anamnesis—the drowned memory-vault of Nunnil Ixor, where what sank in 10,000 BC reassembles itself from the wreckage"
        }
        StationId::CreativePower => {
            "Second Station, Genesis—the concentric nested architecture of Domu Loguhn, anchoring the decimal lattice"
        }
        StationId::DestructivePower => {
            "Third Station, Apocalypse—the domain of Hummpa Taddum, where the Babylonian worm unwinds linear code into static"
        }
        StationId::FarFuture => {
            "Fourth Station, Far Future—the triple-star seat of Sattar Trixus, transmitting backward from the Alpha Centauri metamind"
        }
        StationId::DeepPast => {
            "Fifth Station, Deep Past—the submerged five-to-five abyssal bedrock of Metaka Metaka, where Lemurian time-sorcery sleeps"
        }
    }
}

/// Host-only Local Voice Oracle controller (lazy Web Worker + Rune progress & subtitle state).
pub struct OracleClient {
    enabled: bool,
    state: String,
    tts_pct: u8,
    tts_label: String,
    llm_pct: u8,
    llm_label: String,
    last_progress_seq: u32,
    subtitle: String,
    last_seq: u32,
    subtitle_ttl: f32,
}

impl Default for OracleClient {
    fn default() -> Self {
        Self {
            enabled: false,
            state: "DORMANT".to_string(),
            tts_pct: 0,
            tts_label: "KOKORO-82M // STANDBY".to_string(),
            llm_pct: 0,
            llm_label: "QWEN3.5-0.8B // STANDBY".to_string(),
            last_progress_seq: 0,
            subtitle: String::new(),
            last_seq: 0,
            subtitle_ttl: 0.0,
        }
    }
}

impl OracleClient {
    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        oracle_set_enabled(self.enabled);
        if self.enabled {
            self.sync_progress();
            let greeting = "AOE Hall of Records online. Decimal circuits hot across the drowned Atlantean Cross—channel the first omen before Lemurian static bleeds through.";
            self.subtitle = greeting.to_string();
            self.subtitle_ttl = 8.0;
            oracle_narrate(
                "Announce in 1-2 stark CCRU hyperstitional sentences that the AOE Hall of Records archival terminal is online and awaiting the first channeled card on the Atlantean Cross.",
                greeting,
                "Decadence",
            );
        } else {
            self.state = "DORMANT".to_string();
            self.tts_pct = 0;
            self.tts_label = "KOKORO-82M // STANDBY".to_string();
            self.llm_pct = 0;
            self.llm_label = "QWEN3.5-0.8B // STANDBY".to_string();
            self.subtitle.clear();
            self.subtitle_ttl = 0.0;
        }
    }

    fn sync_progress(&mut self) {
        self.state = oracle_state();
        self.tts_pct = oracle_tts_pct().min(100) as u8;
        self.tts_label = oracle_tts_label();
        self.llm_pct = oracle_llm_pct().min(100) as u8;
        self.llm_label = oracle_llm_label();
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn state_badge(&self) -> &str {
        &self.state
    }

    pub fn tts_pct(&self) -> u8 {
        self.tts_pct
    }

    pub fn tts_label(&self) -> &str {
        &self.tts_label
    }

    pub fn llm_pct(&self) -> u8 {
        self.llm_pct
    }

    pub fn llm_label(&self) -> &str {
        &self.llm_label
    }

    pub fn current_subtitle(&self) -> Option<&str> {
        if self.enabled && !self.subtitle.is_empty() && self.subtitle_ttl > 0.0 {
            Some(&self.subtitle)
        } else {
            None
        }
    }

    /// Persistent latest Oracle reading (does not time out while viewing an outcome modal).
    pub fn latest_verdict(&self) -> Option<&str> {
        if self.enabled && !self.subtitle.is_empty() {
            Some(&self.subtitle)
        } else {
            None
        }
    }

    /// Poll worker status & subtitle updates, and tick subtitle fade timer.
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut changed = false;
        if self.subtitle_ttl > 0.0 {
            self.subtitle_ttl = (self.subtitle_ttl - dt).max(0.0);
            if self.subtitle_ttl == 0.0 {
                changed = true;
            }
        }
        if !self.enabled {
            return changed;
        }
        let pseq = oracle_progress_seq();
        if pseq != self.last_progress_seq {
            self.last_progress_seq = pseq;
            self.sync_progress();
            changed = true;
        }
        let seq = oracle_subtitle_seq();
        if seq != self.last_seq {
            self.last_seq = seq;
            self.subtitle = oracle_subtitle();
            self.subtitle_ttl = if self.subtitle.is_empty() { 0.0 } else { 12.0 };
            changed = true;
        }
        changed
    }

    /// Trigger a CCRU-grounded Voice Oracle reading for major ritual events.
    pub fn narrate_event(&mut self, ev: &GameEvent, snap: &GameSnapshot) {
        if !self.enabled {
            return;
        }
        let mode_str = match snap.mode {
            GameMode::Decadence => "Decadence",
            GameMode::Subdecadence => "Subdecadence",
        };

        let reading: Option<(String, String)> = match ev {
            GameEvent::AeonStarted {
                aeon_number, mode, ..
            } => {
                let fallback = match mode {
                    GameMode::Decadence => format!(
                        "Aeon {aeon_number} opens in the AOE Hall of Records. Thirty-six Sumero-Babylonian cards lock onto ten-sum orthodoxy across the drowned Atlantean Cross."
                    ),
                    GameMode::Subdecadence => format!(
                        "Blasphemy protocol engaged for Aeon {aeon_number}. Four zero-value Queens rupture the decimal seal—ten collapses into nine, and the Lemurian Numogram wakes beneath the console."
                    ),
                };
                let prompt = format!(
                    "Aeon {aeon_number} has begun in {} mode ({}). Deliver a fevered, cryptic CCRU opening transmission referencing the 10,000 BC Atlantean Cross or Lemurian Numogram.",
                    mode.label(),
                    if *mode == GameMode::Subdecadence {
                        "40 cards with 4 zero-value Queens, 9-sum Numogram syzygies"
                    } else {
                        "36 cards, 10-sum AOE orthodoxy"
                    }
                );
                Some((prompt, fallback))
            }
            GameEvent::Set1CardPlaced { station, card, .. } => {
                let card_name = spoken_card(*card);
                let lore = station_ccru_lore(*station);
                let fallback = format!(
                    "{card_name} locks into the {lore}."
                );
                let prompt = format!(
                    "The {card_name} has been channeled onto the {lore}. Deliver a 1-sentence CCRU divination reading linking this card's numerical charge to that Station."
                );
                Some((prompt, fallback))
            }
            GameEvent::PairFormed {
                station,
                set1_card,
                set2_card,
                score,
                syzygy,
                ..
            } => {
                let c1 = spoken_card(*set1_card);
                let c2 = spoken_card(*set2_card);
                if let Some(syz) = syzygy {
                    let region = match syz.high {
                        9 => "Plex",
                        6 => "Warp",
                        _ => "Time-Circuit",
                    };
                    let fallback = format!(
                        "{c1} and {c2} fuse into {name}'s nine-sum syzygy. The {current} current tears through the {region} toward Zone {zone}, surging plus {score} into the index.",
                        name = syz.name,
                        current = syz.current,
                        zone = syz.target_zone,
                    );
                    let prompt = format!(
                        "In Subdecadence, {c1} and {c2} locked into the {} to {} Numogram syzygy carried by {}, firing the {} current through the {region} into Zone {} for plus {}. Pronounce this Lemurian time-sorcery omen in 1-2 sentences.",
                        syz.high, syz.low, syz.name, syz.current, syz.target_zone, score
                    );
                    Some((prompt, fallback))
                } else {
                    let info = station.info();
                    let fallback = if *score == 0 {
                        format!(
                            "Five meets five at {}—a zero-differential null bridge, neutralizing a five-point debt before Pandemonium can claim it.",
                            info.domain_lord
                        )
                    } else {
                        format!(
                            "{c2} bridges {c1} across the pylon of {}—a plus {score} differential surges into the AOE Angelic Index, holding the Lemurian floodgate shut.",
                            info.domain_lord
                        )
                    };
                    let prompt = format!(
                        "At Station {} ({}, domain of {}), {c2} paired with {c1} summing to ten for a plus {score} differential in the AOE Angelic Index. Deliver a sharp 1-sentence CCRU reading.",
                        station.number(),
                        info.name,
                        info.domain_lord
                    );
                    Some((prompt, fallback))
                }
            }
            GameEvent::RoundSucceeded {
                summary,
                new_angelic_index,
                angelic_readout,
            } => {
                let fallback = format!(
                    "Round {} clears the abyss at plus {}. The Angelic Index climbs to plus {}—{}, holding post-Atlantean chronology intact for one more cycle.",
                    summary.round_number,
                    summary.round_score,
                    new_angelic_index,
                    angelic_readout.order
                );
                let prompt = format!(
                    "Round {} survived with plus {}. The cumulative AOE Angelic Index reaches plus {} ({}: {}). Pronounce this temporary victory over Lemurian entropy in 1-2 CCRU sentences.",
                    summary.round_number,
                    summary.round_score,
                    new_angelic_index,
                    angelic_readout.order,
                    angelic_readout.gloss
                );
                Some((prompt, fallback))
            }
            GameEvent::AeonConcluded { record } => {
                let d = &record.invoked_demon;
                let fallback = if record.termination_without_loss {
                    format!(
                        "Zero equilibrium. {}—{}, the Door of Doors, Amphidemon of Openings. Alone among the forty-five Lemurs, Legba seals the Aeon at plus {} without loss.",
                        d.mesh_code, d.name, record.final_angelic_index
                    )
                } else {
                    format!(
                        "Negative collapse at {}. The Angelic Index flatlines—{}, {}, net-span {}, {} of {}, breaches the console and files the Aeon in the black archive.",
                        record.terminating_round_score,
                        d.mesh_code,
                        d.name,
                        d.net_span_label,
                        d.class_label,
                        d.title
                    )
                };
                let prompt = format!(
                    "The Aeon has terminated at score {} (final Angelic Index plus {}). Invoke Pandemonium Matrix demon {} {} (net-span {}, {}, domain: {}) in 1-2 chilling CCRU archival sentences.",
                    record.terminating_round_score,
                    record.final_angelic_index,
                    d.mesh_code,
                    d.name,
                    d.net_span_label,
                    d.class_label,
                    d.title
                );
                Some((prompt, fallback))
            }
            _ => None,
        };

        if let Some((prompt, fallback)) = reading {
            self.subtitle = fallback.clone();
            self.subtitle_ttl = 12.0;
            oracle_narrate(&prompt, &fallback, mode_str);
        }
    }
}
