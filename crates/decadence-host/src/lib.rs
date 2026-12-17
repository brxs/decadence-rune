//! Host 3D Ritual Console — 100% pure Rust Rune + Relic WASM application for Decadence Rune.
//!
//! Renders the Matrix-green (`#00FF66`) Atlantean Cross & Subdecadence Infrared-crimson
//! (`#FF2040`) CCRU Numogram table in Relic (`wgpu` + `glam`), renders the entire CRT HUD
//! and QR uplink dock natively in Rune (`relic-rune` + `rune`), runs the authoritative
//! `decadence_core::GameEngine`, and hosts real Iroh 1.7 QUIC-over-relay networking via
//! `decadence_net::HostNet`.

mod avatars;
mod card_tex;
mod hud;
mod oracle;
mod qr;
mod scene;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use decadence_core::deck::GameMode;
use decadence_core::game::{GameConfig, GameEngine};
use decadence_core::protocol::{ClientMsg, GameEvent, GameSnapshot, HostMsg};
use decadence_net::HostNet;
use relic_rune::prelude::*;
use rune::{Pixels, Tx, Waker};
use wasm_bindgen::prelude::*;

use crate::oracle::OracleClient;
use crate::qr::build_qr_pixels;
use crate::scene::{HostScene, HudProjections};

enum NetBootResult {
    Ready(HostNet),
    Failed(String),
}

pub struct HostAppState {
    pub scene_ctrl: HostScene,
    pub engine: GameEngine,
    pub snapshot: GameSnapshot,
    pub projections: HudProjections,
    pub net: Option<HostNet>,
    net_boot_rx: Rc<RefCell<Option<NetBootResult>>>,
    pub net_status: String,
    pub peer_count: usize,
    pub join_url: String,
    pub qr_pixels: Option<Pixels>,
    pub qr_collapsed: bool,
    pub show_rules: bool,
    pub copied_flash: f32,
    pub oracle: OracleClient,
    pub ticker_history: Vec<String>,
    peer_to_player: HashMap<String, String>,
    player_to_peer: HashMap<String, String>,
    pub viewport_w: f32,
    pub viewport_h: f32,
    ui_dirty: bool,
    last_proj_hash: u64,
    render_accum: f32,
}

impl Default for HostAppState {
    fn default() -> Self {
        let now_ms = js_sys::Date::now() as u64;
        let rand_bits = (js_sys::Math::random() * (u32::MAX as f64)) as u64;
        let seed = now_ms ^ (rand_bits << 21) ^ 0xCC90_DECA_D30C_E001;
        let session_id = format!("AOE-{:04X}", (seed & 0xFFFF) as u16);

        let engine = GameEngine::with_config(
            session_id,
            seed,
            GameConfig {
                prompt_on_ambiguous_pair: true,
            },
        );
        let snapshot = engine.snapshot();

        Self {
            scene_ctrl: HostScene::new(),
            engine,
            snapshot,
            projections: HudProjections::default(),
            net: None,
            net_boot_rx: Rc::new(RefCell::new(None)),
            net_status: "BOOTING IROH RELAY...".to_string(),
            peer_count: 0,
            join_url: String::new(),
            qr_pixels: None,
            qr_collapsed: false,
            show_rules: false,
            copied_flash: 0.0,
            oracle: OracleClient::default(),
            ticker_history: vec![
                "CCRU // DECADENCE_RUNE CONSOLE INITIALIZED :: ATLANTEAN CROSS ONLINE".to_string(),
                "STATIONS [+9 NUNNIL IXOR] [+8 DOMU LOGUHN] [+7 HUMMPA TADDUM] [+6 SATTAR TRIXUS] [+5 METAKA METAKA]".to_string(),
            ],
            peer_to_player: HashMap::new(),
            player_to_peer: HashMap::new(),
            viewport_w: 1440.0,
            viewport_h: 900.0,
            ui_dirty: true,
            last_proj_hash: 0,
            render_accum: 1.0,
        }
    }
}

impl HostAppState {
    pub fn set_mode(&mut self, subdecadence: bool) {
        let mode = if subdecadence {
            GameMode::Subdecadence
        } else {
            GameMode::Decadence
        };
        if let Ok(events) = self.engine.set_mode(mode) {
            self.broadcast_events_and_snapshot(events);
        }
    }

    pub fn start_aeon(&mut self) {
        if let Ok(events) = self.engine.start_aeon() {
            self.broadcast_events_and_snapshot(events);
        }
    }

    pub fn start_next_round(&mut self) {
        if let Ok(events) = self.engine.start_next_round() {
            self.broadcast_events_and_snapshot(events);
        }
    }

    pub fn return_to_lobby(&mut self) {
        let events = self.engine.return_to_lobby();
        self.broadcast_events_and_snapshot(events);
    }

    fn poll_network(&mut self) -> bool {
        let mut changed = false;

        // Check if async HostNet::start() finished
        if self.net.is_none() {
            if let Some(res) = self.net_boot_rx.borrow_mut().take() {
                match res {
                    NetBootResult::Ready(host_net) => {
                        let ticket = host_net.join_ticket();
                        let base_url = browser_base_url();
                        let join_url = format!("{base_url}#join={ticket}");
                        web_sys::console::info_1(&JsValue::from_str(&format!(
                            "[HOST_JOIN_URL] {join_url}"
                        )));
                        self.qr_pixels = build_qr_pixels(&join_url);
                        self.join_url = join_url;
                        self.net_status = "ONLINE // IROH_RELAY_ACTIVE".to_string();
                        self.net = Some(host_net);
                        changed = true;
                    }
                    NetBootResult::Failed(err) => {
                        web_sys::console::warn_1(&JsValue::from_str(&format!(
                            "HostNet::start error (running offline 3D console): {err}"
                        )));
                        self.net_status = format!("OFFLINE // {err}");
                        changed = true;
                    }
                }
            }
        }

        let Some(net) = &self.net else {
            return changed;
        };

        let new_peers = net.peer_count();
        if new_peers != self.peer_count {
            self.peer_count = new_peers;
            changed = true;
        }

        let disconnected = net.poll_disconnected();
        let incoming = net.poll_incoming();

        for peer_id in disconnected {
            changed = true;
            if let Some(player_id) = self.peer_to_player.remove(&peer_id) {
                self.player_to_peer.remove(&player_id);
                if let Ok(events) = self.engine.leave_player(&player_id) {
                    self.broadcast_events_and_snapshot(events);
                }
            }
        }

        for (peer_id, msg) in incoming {
            changed = true;
            match msg {
                ClientMsg::Ping { seq } => {
                    if let Some(net) = &self.net {
                        net.send_to(&peer_id, &HostMsg::Pong { seq });
                    }
                }
                ClientMsg::Join {
                    player_id,
                    name,
                    avatar,
                } => match self.engine.join_player(player_id.clone(), name, avatar) {
                    Ok(events) => {
                        self.peer_to_player
                            .insert(peer_id.clone(), player_id.clone());
                        self.player_to_peer
                            .insert(player_id.clone(), peer_id.clone());

                        let snap = self.engine.snapshot();
                        if let Some(net) = &self.net {
                            net.send_to(
                                &peer_id,
                                &HostMsg::Welcome {
                                    session_id: snap.session_id.clone(),
                                    your_player_id: player_id,
                                    snapshot: snap,
                                },
                            );
                        }
                        self.broadcast_events_and_snapshot(events);
                    }
                    Err(e) => {
                        if let Some(net) = &self.net {
                            net.send_to(
                                &peer_id,
                                &HostMsg::Error {
                                    code: e.code().to_string(),
                                    message: e.to_string(),
                                },
                            );
                        }
                    }
                },
                other => {
                    let Some(sender_id) = self.peer_to_player.get(&peer_id).cloned() else {
                        if let Some(net) = &self.net {
                            net.send_to(
                                &peer_id,
                                &HostMsg::Error {
                                    code: "NOT_JOINED".to_string(),
                                    message: "Send Join before ritual actions".to_string(),
                                },
                            );
                        }
                        continue;
                    };

                    match self.engine.handle_client_msg(&sender_id, other) {
                        Ok((events, channeling_opt)) => {
                            if let Some(chan) = channeling_opt {
                                if let Some(net) = &self.net {
                                    net.broadcast(&HostMsg::ChannelingUpdate(Some(chan)));
                                }
                                self.snapshot = self.engine.snapshot();
                            }
                            if !events.is_empty() {
                                self.broadcast_events_and_snapshot(events);
                            }
                        }
                        Err(e) => {
                            if let Some(net) = &self.net {
                                net.send_to(
                                    &peer_id,
                                    &HostMsg::Error {
                                        code: e.code().to_string(),
                                        message: e.to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }

        changed
    }

    fn broadcast_events_and_snapshot(&mut self, events: Vec<GameEvent>) {
        let snap = self.engine.snapshot();
        for ev in &events {
            self.scene_ctrl.on_event(ev, &snap);
            self.oracle.narrate_event(ev, &snap);
            if let Some(line) = format_ticker_event(ev) {
                self.ticker_history.insert(0, line);
                if self.ticker_history.len() > 8 {
                    self.ticker_history.truncate(8);
                }
            }
            if let Some(net) = &self.net {
                net.broadcast(&HostMsg::Event(ev.clone()));
            }
        }
        if let Some(net) = &self.net {
            net.broadcast(&HostMsg::Snapshot(snap.clone()));
        }
        self.snapshot = snap;
    }
}

fn browser_base_url() -> String {
    if let Some(win) = web_sys::window() {
        let loc = win.location();
        let origin = loc.origin().unwrap_or_default();
        let pathname = loc.pathname().unwrap_or_else(|_| "/".to_string());
        return format!("{origin}{pathname}");
    }
    "http://127.0.0.1:8080/".to_string()
}

fn on_setup(s: &mut HostAppState, waker: Waker) {
    let slot = Rc::clone(&s.net_boot_rx);
    let waker_boot = waker.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let res = match HostNet::start().await {
            Ok(host_net) => NetBootResult::Ready(host_net),
            Err(err) => NetBootResult::Failed(err),
        };
        *slot.borrow_mut() = Some(res);
        waker_boot();
    });

    // Keep draining Iroh incoming Join/Channel messages even when the Host tab is backgrounded
    // (Chrome/Safari pause requestAnimationFrame in background tabs, but still run setInterval).
    if let Some(win) = web_sys::window() {
        let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            waker();
        });
        let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            250,
        );
        cb.forget();
    }
}

fn on_poll(s: &mut HostAppState, _clock_secs: f64, _tx: &mut Tx) -> bool {
    let net_changed = s.poll_network();
    let oracle_changed = s.oracle.tick(0.0);
    net_changed || oracle_changed
}

fn on_key(s: &mut HostAppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.text_focused() {
        return false;
    }
    match &ev.key {
        Key::Escape => {
            if s.show_rules {
                s.show_rules = false;
                true
            } else {
                false
            }
        }
        Key::Text(t) if t.eq_ignore_ascii_case("q") => {
            s.qr_collapsed = !s.qr_collapsed;
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("v") => {
            s.oracle.toggle();
            true
        }
        Key::Text(t) if t == "?" => {
            s.show_rules = !s.show_rules;
            true
        }
        _ => false,
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&JsValue::from_str(&format!(
            "decadence-host panic: {info}"
        )));
    }));

    let mut post = PostProcessConfig::default();
    post.bloom.enabled = true;
    post.bloom.threshold = 0.72;
    post.bloom.intensity = 0.52;
    post.bloom.radius = 0.88;
    post.ssao.enabled = false;
    post.fxaa = true;

    let spec = AppSpec {
        setup: Some(on_setup),
        poll: Some(on_poll),
        on_key: Some(on_key),
        ..AppSpec::new(
            "DECADENCE RUNE // HOST CONSOLE",
            (1440.0, 900.0),
            HostAppState::default,
            hud::view,
        )
    };

    App::new(spec)
        .with_relic_config(
            RelicConfig::new()
                // 1× MSAA + FXAA avoids 4× multisampled HDR/depth targets, MSAA resolve passes,
                // and multisampled shader variants on WebGPU for faster Frame-1 cold start.
                .formats(TargetFormats {
                    samples: 1,
                    ..TargetFormats::default()
                })
                .post_processing(Some(post))
                .on_tick(|s: &mut HostAppState, dt: f32| {
                    if s.copied_flash > 0.0 {
                        let was_pos = s.copied_flash > 0.0;
                        s.copied_flash = (s.copied_flash - dt).max(0.0);
                        if was_pos && s.copied_flash == 0.0 {
                            s.ui_dirty = true;
                        }
                    }
                    if s.oracle.tick(dt) {
                        s.ui_dirty = true;
                    }
                    if s.poll_network() {
                        s.ui_dirty = true;
                    }
                })
                .is_animating(|_| true)
                .on_frame(move |s: &mut HostAppState, frame: &mut RelicFrame<'_>| {
                    let dt = frame.dt();
                    let active_motion = s.snapshot.channeling.is_some()
                        || s.ui_dirty
                        || s.copied_flash > 0.0;
                    let min_interval = if active_motion { 1.0 / 60.0 } else { 1.0 / 30.0 };
                    s.render_accum += dt;
                    if s.render_accum < min_interval {
                        return;
                    }
                    let step_dt = s.render_accum.min(0.1);
                    s.render_accum = 0.0;

                    let dev = frame.device();
                    {
                        let renderer = frame.pool_mut().viewport_mut(dev, 0).renderer_mut();
                        if renderer.render_bundles() {
                            renderer.set_render_bundles(false);
                        }
                        if renderer.depth_prepass() {
                            renderer.set_depth_prepass(false);
                        }
                    }

                    if let Some([_x, _y, w, h]) = frame.slot_rect(0) {
                        let nw = w.max(1.0);
                        let nh = h.max(1.0);
                        if (nw - s.viewport_w).abs() > 0.5 || (nh - s.viewport_h).abs() > 0.5 {
                            s.viewport_w = nw;
                            s.viewport_h = nh;
                            s.ui_dirty = true;
                        }
                    }

                    let (scene, camera, projections) = s.scene_ctrl.update_and_build(
                        step_dt,
                        &s.snapshot,
                        s.viewport_w,
                        s.viewport_h,
                    );
                    let proj_hash = hash_projections(&projections);
                    let proj_changed = proj_hash != s.last_proj_hash;
                    if proj_changed {
                        s.last_proj_hash = proj_hash;
                        s.projections = projections;
                    }
                    frame.present_scene(0, &scene, &camera, Some(post));

                    // Only trigger Rune text/layout rebuild when state or quantized pin coords changed!
                    if s.ui_dirty || proj_changed {
                        s.ui_dirty = false;
                        frame.invalidate_ui();
                    }
                }),
        )
        .run();
}

/// Fast FNV-1a hash of quantized (2px) 2D pin positions so subpixel camera sway
/// never triggers redundant 60-120Hz Rune UI text/layout rebuilds.
fn hash_projections(p: &HudProjections) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100000001b3);
    };
    mix(p.stations.len() as u64);
    for st in &p.stations {
        mix(st.number as u64);
        mix((st.x * 0.5) as i32 as u64);
        mix((st.y * 0.5) as i32 as u64);
        if let (Some(ax), Some(ay), Some(sc)) = (st.arc_x, st.arc_y, st.pair_score) {
            mix((ax * 0.5) as i32 as u64);
            mix((ay * 0.5) as i32 as u64);
            mix(sc as u64);
        }
    }
    mix(p.players.len() as u64);
    for pl in &p.players {
        mix((pl.x * 0.5) as i32 as u64);
        mix((pl.y * 0.5) as i32 as u64);
        mix(pl.active as u64);
        mix(pl.connected as u64);
        mix(pl.volunteering as u64);
        mix((pl.channeling * 25.0) as u64);
    }
    mix(p.numogram_zones.len() as u64);
    for z in &p.numogram_zones {
        mix(z.zone as u64);
        mix((z.x * 0.5) as i32 as u64);
        mix((z.y * 0.5) as i32 as u64);
    }
    h
}

fn format_ticker_event(ev: &GameEvent) -> Option<String> {
    match ev {
        GameEvent::PlayerJoined { player } => Some(format!(
            "ADEPT CONNECTED :: {} [{}]",
            player.name.to_uppercase(),
            player.avatar.label().to_uppercase()
        )),
        GameEvent::PlayerReconnected { player_id } => {
            Some(format!("CONDUIT RESTORED :: {player_id}"))
        }
        GameEvent::PlayerLeft { player_id } => Some(format!("SIGNAL LOST :: {player_id}")),
        GameEvent::ModeChanged { mode } => match mode {
            GameMode::Decadence => {
                Some("PROTOCOL SHIFT :: DECADENCE [10-SUM // ATLANTEAN CROSS]".to_string())
            }
            GameMode::Subdecadence => {
                Some("ERR: SYZYGY_9 // SUBDECADENCE ACTIVE // CCRU NUMOGRAM PROJECTED".to_string())
            }
        },
        GameEvent::AeonStarted {
            aeon_number, mode, ..
        } => Some(format!(
            "AEON_{:02} INITIATED :: {} PROTOCOL ENGAGED",
            aeon_number,
            mode.label().to_uppercase()
        )),
        GameEvent::Set1CardPlaced { station, card, .. } => {
            let info = station.info();
            Some(format!(
                "ST_0{} [+{}] {} // {} <= {}",
                station.number(),
                info.charge,
                info.name.to_uppercase(),
                info.domain_lord.to_uppercase(),
                card
            ))
        }
        GameEvent::PairFormed {
            station,
            set1_card,
            set2_card,
            score,
            syzygy,
            ..
        } => {
            if let Some(syz) = syzygy {
                Some(format!(
                    "SYZYGY {}::{} {} // {} -> Z{} (+{} ANGELIC_IDX)",
                    syz.high,
                    syz.low,
                    syz.name.to_uppercase(),
                    syz.current.to_uppercase(),
                    syz.target_zone,
                    score
                ))
            } else {
                Some(format!(
                    "PAIR ARC ST_0{} :: {}:{} = +{} // ANGELIC_IDX",
                    station.number(),
                    set1_card.value(),
                    set2_card.value(),
                    score
                ))
            }
        }
        GameEvent::Set2CardUnmatched { card, .. } => {
            Some(format!("UNMATCHED_SET2 :: {} // ZERO PENALTY", card))
        }
        GameEvent::RoundSucceeded {
            summary,
            new_angelic_index,
            ..
        } => Some(format!(
            "ROUND_{:02} COMPLETE :: +{} => AOE_IDX +{}",
            summary.round_number, summary.round_score, new_angelic_index
        )),
        GameEvent::AeonConcluded { record } => Some(format!(
            "PANDEMONIUM INVOCATION :: {} {} [{}] // {}",
            record.invoked_demon.mesh_code.to_uppercase(),
            record.invoked_demon.name.to_uppercase(),
            record.invoked_demon.net_span_label,
            record.invoked_demon.title.to_uppercase()
        )),
        _ => None,
    }
}
