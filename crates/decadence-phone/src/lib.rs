//! Decadence Rune — Phone 3D Controller (100% pure Rune + Relic + Iroh WASM).

mod avatars;
mod card_tex;
mod scene;
mod ui;

use std::cell::RefCell;
use std::rc::Rc;

use decadence_core::deck::GameMode;
use decadence_core::game::GamePhase;
use decadence_core::lore::StationId;
use decadence_core::protocol::{AvatarId, ClientMsg, GameEvent, GameSnapshot, HostMsg};
use decadence_net::ClientNet;
use relic_rune::prelude::*;
use rune::{TextEdit, Tx, Waker};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::scene::{CachedAssets, SceneParams, build_phone_scene};

const COMMIT_THRESHOLD: f32 = 0.72;
const CHANNEL_SEND_INTERVAL_SEC: f32 = 0.04; // ~25 Hz

const STORAGE_PLAYER_ID: &str = "decadence_phone_player_id";
const STORAGE_NAME: &str = "decadence_phone_name";
const STORAGE_AVATAR: &str = "decadence_phone_avatar";

#[derive(Default)]
struct NetSlot {
    client: Option<ClientNet>,
    status: String,
    stage: String,
    last_error: Option<String>,
    waker: Option<Waker>,
    dirty: bool,
}

/// Complete domain + 3D + networking state for the pure Rune Phone Controller.
pub struct PhoneAppState {
    assets: CachedAssets,
    net: Rc<RefCell<NetSlot>>,
    pub(crate) snapshot: Option<GameSnapshot>,
    pub(crate) ticket: String,
    pub(crate) my_player_id: String,
    pub(crate) handle_edit: TextEdit,
    pub(crate) selected_avatar: AvatarId,
    pub(crate) onboarding: bool,
    pub(crate) show_rules: bool,

    // Timing & animations
    elapsed_sec: f32,
    dragging: bool,
    pub(crate) target_swipe_progress: f32,
    target_tilt_x: f32,
    pub(crate) swipe_progress: f32,
    tilt_x: f32,
    gyro_x: f32,
    gyro_y: f32,
    last_channel_send_sec: f32,
    last_join_retry_sec: f32,
    launch_anim: f32,
    awaken_anim: f32,
    pub(crate) commit_flash: f32,
    pub(crate) volunteering: bool,
    last_ui_sig: u32,

    pub(crate) last_event_text: String,
}

impl Default for PhoneAppState {
    fn default() -> Self {
        let ticket = parse_join_ticket();
        let my_player_id = get_or_create_player_id();
        let saved_avatar = load_session_str(STORAGE_AVATAR)
            .and_then(|s| s.parse::<u8>().ok())
            .and_then(AvatarId::from_u8)
            .unwrap_or(AvatarId::HangedNode);

        let default_handle = {
            let suffix = my_player_id
                .chars()
                .rev()
                .take(4)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
                .to_uppercase();
            format!("ADEPT_{suffix}")
        };
        let initial_name = load_session_str(STORAGE_NAME)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(default_handle);

        let mut handle_edit = TextEdit::default();
        handle_edit.text = initial_name;
        handle_edit.anchor = handle_edit.text.len();
        handle_edit.focus = handle_edit.text.len();

        Self {
            assets: CachedAssets::new(),
            net: Rc::new(RefCell::new(NetSlot {
                client: None,
                status: "standby".to_string(),
                stage: String::new(),
                last_error: None,
                waker: None,
                dirty: false,
            })),
            snapshot: None,
            ticket,
            my_player_id,
            handle_edit,
            selected_avatar: saved_avatar,
            onboarding: true,
            show_rules: false,
            elapsed_sec: 0.0,
            dragging: false,
            target_swipe_progress: 0.0,
            target_tilt_x: 0.0,
            swipe_progress: 0.0,
            tilt_x: 0.0,
            gyro_x: 0.0,
            gyro_y: 0.0,
            last_channel_send_sec: -1.0,
            last_join_retry_sec: 0.0,
            launch_anim: 0.0,
            awaken_anim: 0.0,
            commit_flash: 0.0,
            volunteering: false,
            last_ui_sig: 0,
            last_event_text: "AWAITING_JACK_IN // SELECT_AVATAR".to_string(),
        }
    }
}

impl PhoneAppState {
    pub(crate) fn current_mode(&self) -> GameMode {
        self.snapshot
            .as_ref()
            .map(|s| s.mode)
            .unwrap_or(GameMode::Decadence)
    }

    pub(crate) fn is_connected(&self) -> bool {
        self.net
            .borrow()
            .client
            .as_ref()
            .is_some_and(|c| c.is_connected())
    }

    pub(crate) fn net_status(&self) -> String {
        self.net.borrow().status.clone()
    }

    pub(crate) fn net_stage(&self) -> String {
        self.net.borrow().stage.clone()
    }

    pub(crate) fn last_error(&self) -> Option<String> {
        self.net.borrow().last_error.clone()
    }

    pub(crate) fn is_my_channel_turn(&self) -> bool {
        let Some(snap) = &self.snapshot else {
            return false;
        };
        snap.phase == GamePhase::AwaitingChannel
            && snap.active_player_id.as_deref() == Some(self.my_player_id.as_str())
    }

    fn is_in_active_round(&self) -> bool {
        let Some(snap) = &self.snapshot else {
            return false;
        };
        matches!(
            snap.phase,
            GamePhase::AwaitingChannel
                | GamePhase::AwaitingStationChoice { .. }
                | GamePhase::AwaitingPassConduit
        )
    }

    pub(crate) fn phase_short_label(&self) -> &'static str {
        match self.snapshot.as_ref().map(|s| &s.phase) {
            None | Some(GamePhase::Lobby) => "LOBBY",
            Some(GamePhase::AwaitingChannel) => "CHANNEL",
            Some(GamePhase::AwaitingStationChoice { .. }) => "PYLON",
            Some(GamePhase::AwaitingPassConduit) => "CONDUIT",
            Some(GamePhase::RoundComplete) => "CLEAR",
            Some(GamePhase::AeonConcluded) => "SEALED",
        }
    }

    pub(crate) fn action_banner_copy(&self) -> (String, bool) {
        if self.onboarding {
            return ("> SELECT DIVINATION AVATAR".to_string(), false);
        }
        let Some(snap) = &self.snapshot else {
            return ("> SYNCING_ALTAR...".to_string(), false);
        };
        let is_active = snap.active_player_id.as_deref() == Some(self.my_player_id.as_str());
        let active_name = snap
            .active_player_id
            .as_ref()
            .and_then(|aid| snap.players.iter().find(|p| &p.id == aid))
            .map(|p| p.name.as_str())
            .unwrap_or("ADEPT");

        match &snap.phase {
            GamePhase::Lobby => (
                format!("> LOBBY ({} ADEPTS) // STANDBY", snap.players.len()),
                false,
            ),
            GamePhase::AwaitingChannel if is_active => {
                if self.swipe_progress >= COMMIT_THRESHOLD {
                    ("> RELEASE // COMMIT_CARD".to_string(), true)
                } else {
                    ("> SWIPE UP // CHANNEL_CARD".to_string(), true)
                }
            }
            GamePhase::AwaitingChannel => {
                if self.volunteering {
                    ("> PULSING VOLUNTEER...".to_string(), true)
                } else {
                    (format!("> {active_name} // HOLD TO VOLUNTEER"), false)
                }
            }
            GamePhase::AwaitingStationChoice { .. } if is_active => {
                ("> SELECT TARGET PYLON".to_string(), true)
            }
            GamePhase::AwaitingStationChoice { .. } => {
                (format!("> {active_name} // PYLON CHOICE"), false)
            }
            GamePhase::AwaitingPassConduit if is_active => ("> PASS THE CONDUIT".to_string(), true),
            GamePhase::AwaitingPassConduit => {
                if self.volunteering {
                    ("> PULSING VOLUNTEER...".to_string(), true)
                } else {
                    ("> HOLD DECK // VOLUNTEER".to_string(), false)
                }
            }
            GamePhase::RoundComplete => (
                format!("> ROUND CLEAR // IDX {}", snap.aeon_angelic_index),
                false,
            ),
            GamePhase::AeonConcluded => ("> AEON SEALED // INVOCATION".to_string(), true),
        }
    }

    pub(crate) fn select_avatar(&mut self, idx: u8) {
        if let Some(av) = AvatarId::from_u8(idx) {
            self.selected_avatar = av;
            save_session_str(STORAGE_AVATAR, &idx.to_string());
        }
    }

    pub(crate) fn cycle_avatar(&mut self, delta: i32) {
        let cur = self.selected_avatar.as_u8() as i32;
        let next = (cur + delta).rem_euclid(6) as u8;
        self.select_avatar(next);
    }

    pub(crate) fn connect_now(&mut self) {
        // Request iOS Safari DeviceOrientation permission inside this user gesture
        gyro_request_permission();
        let ticket = {
            let fresh = parse_join_ticket();
            if !fresh.is_empty() {
                self.ticket = fresh;
            }
            self.ticket.clone()
        };
        if ticket.is_empty() {
            self.net.borrow_mut().last_error =
                Some("Missing #join=<ticket> in URL. Scan Host QR code.".to_string());
            return;
        }

        let handle = {
            let t = self.handle_edit.text.trim();
            if t.is_empty() {
                format!("ADEPT_{}", &self.my_player_id[self.my_player_id.len().saturating_sub(4)..].to_uppercase())
            } else {
                t.to_string()
            }
        };
        save_session_str(STORAGE_NAME, &handle);
        save_session_str(STORAGE_AVATAR, &self.selected_avatar.as_u8().to_string());

        let player_id = self.my_player_id.clone();
        let avatar = self.selected_avatar;

        {
            let mut slot = self.net.borrow_mut();
            slot.client = None;
            slot.status = "connecting".to_string();
            slot.stage = "BINDING_IROH".to_string();
            slot.last_error = None;
            slot.dirty = true;
        }

        let net_slot = Rc::clone(&self.net);
        spawn_local(async move {
            let stage_slot = Rc::clone(&net_slot);
            let res = ClientNet::connect_with_progress(&ticket, move |stage| {
                let mut slot = stage_slot.borrow_mut();
                slot.stage = stage.to_string();
                slot.dirty = true;
                if let Some(w) = slot.waker.as_ref() {
                    w();
                }
            })
            .await;

            match res {
                Ok(client) => {
                    client.send(&ClientMsg::Join {
                        player_id,
                        name: handle,
                        avatar,
                    });
                    let mut slot = net_slot.borrow_mut();
                    slot.status = "connected".to_string();
                    slot.stage = "AWAITING_WELCOME".to_string();
                    slot.client = Some(client);
                    slot.dirty = true;
                    if let Some(w) = slot.waker.as_ref() {
                        w();
                    }
                }
                Err(err) => {
                    let mut slot = net_slot.borrow_mut();
                    slot.status = format!("disconnected: {err}");
                    slot.stage.clear();
                    slot.last_error = Some(err);
                    slot.dirty = true;
                    if let Some(w) = slot.waker.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    fn send_msg(&self, msg: &ClientMsg) {
        if let Some(client) = self.net.borrow().client.as_ref() {
            client.send(msg);
        }
    }

    pub(crate) fn on_drag_down(&mut self) {
        gyro_request_permission();
        if self.onboarding || self.show_rules {
            return;
        }
        if self.is_my_channel_turn() {
            if self.launch_anim > 0.0 {
                return;
            }
            self.dragging = true;
            self.target_swipe_progress = 0.02;
            self.target_tilt_x = 0.0;
        } else if self.is_in_active_round() && !self.volunteering {
            self.volunteering = true;
            self.send_msg(&ClientMsg::PulseVolunteer { active: true });
        }
    }

    pub(crate) fn on_drag_move(&mut self, dx: f32, dy: f32, w: f32, h: f32) {
        if !self.dragging || !self.is_my_channel_turn() {
            return;
        }
        let vh = h.max(220.0);
        let vw = w.max(200.0);
        // Upward drag (`dy < 0`) maps across ~42% of viewport height
        self.target_swipe_progress = (-dy / (vh * 0.42)).clamp(0.0, 1.0);
        self.target_tilt_x = (dx / (vw * 0.34)).clamp(-1.0, 1.0);

        if self.elapsed_sec - self.last_channel_send_sec >= CHANNEL_SEND_INTERVAL_SEC {
            self.last_channel_send_sec = self.elapsed_sec;
            let combined_tilt = (self.target_tilt_x + self.gyro_x * 0.45).clamp(-1.0, 1.0);
            self.send_msg(&ClientMsg::ChannelProgress {
                progress: self.target_swipe_progress,
                tilt_x: combined_tilt,
            });
        }
    }

    /// Returns `true` if a card commit was fired (trigger haptic).
    pub(crate) fn on_drag_up(&mut self) -> bool {
        let mut committed = false;

        if self.dragging {
            self.dragging = false;
            if self.is_my_channel_turn() && self.target_swipe_progress >= COMMIT_THRESHOLD {
                self.send_msg(&ClientMsg::CommitChannel {
                    station_choice: None,
                });
                self.launch_anim = 0.01;
                self.commit_flash = 1.0;
                self.target_swipe_progress = 0.0;
                committed = true;
            } else {
                self.target_swipe_progress = 0.0;
                self.target_tilt_x = 0.0;
                self.send_msg(&ClientMsg::ChannelProgress {
                    progress: 0.0,
                    tilt_x: 0.0,
                });
            }
        }

        if self.volunteering {
            self.volunteering = false;
            self.send_msg(&ClientMsg::PulseVolunteer { active: false });
        }

        committed
    }

    pub(crate) fn on_drag_cancel(&mut self) {
        if self.dragging {
            self.dragging = false;
            self.target_swipe_progress = 0.0;
            self.target_tilt_x = 0.0;
            self.send_msg(&ClientMsg::ChannelProgress {
                progress: 0.0,
                tilt_x: 0.0,
            });
        }
        if self.volunteering {
            self.volunteering = false;
            self.send_msg(&ClientMsg::PulseVolunteer { active: false });
        }
    }

    pub(crate) fn choose_station(&mut self, station_num: u8) {
        self.send_msg(&ClientMsg::ChooseStation {
            station: StationId::from_number(station_num),
        });
    }

    pub(crate) fn pass_conduit(&mut self, next_player_id: String) {
        self.send_msg(&ClientMsg::PassConduit { next_player_id });
    }

    fn poll_network(&mut self) -> bool {
        let mut changed = false;
        let messages = {
            let mut slot = self.net.borrow_mut();
            if slot.dirty {
                slot.dirty = false;
                changed = true;
            }
            let msgs = slot
                .client
                .as_ref()
                .map(|c| c.poll_incoming())
                .unwrap_or_default();
            if let Some(c) = slot.client.as_ref() {
                let st = c.status();
                if st != slot.status {
                    slot.status = st;
                    changed = true;
                }
            }
            msgs
        };

        for msg in messages {
            changed = true;
            match msg {
                HostMsg::Welcome {
                    your_player_id,
                    snapshot,
                    ..
                } => {
                    self.my_player_id = your_player_id;
                    self.onboarding = false;
                    self.snapshot = Some(snapshot);
                    self.last_event_text = "LINK_OK // JACKED_INTO_ALTAR".to_string();
                }
                HostMsg::Snapshot(snap) => {
                    self.onboarding = false;
                    self.snapshot = Some(snap);
                }
                HostMsg::Event(ev) => {
                    self.last_event_text = format_event(&ev);
                }
                HostMsg::ChannelingUpdate(ch) => {
                    if let Some(snap) = &mut self.snapshot {
                        snap.channeling = ch;
                    }
                }
                HostMsg::Error { code, message } => {
                    self.net.borrow_mut().last_error = Some(format!("{code}: {message}"));
                }
                HostMsg::Pong { .. } => {}
            }
        }
        changed
    }

    fn step_physics(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.001, 0.05);
        self.elapsed_sec += dt;

        let prev_prog = self.swipe_progress;
        let prev_flash = self.commit_flash;

        let spring_rate = if self.dragging { 18.0 } else { 11.0 };
        let alpha = (dt * spring_rate).clamp(0.0, 1.0);
        self.swipe_progress += (self.target_swipe_progress - self.swipe_progress) * alpha;
        self.tilt_x += (self.target_tilt_x - self.tilt_x) * alpha;

        // Smooth phone gyroscope tilt (gamma/beta normalized to -1..1)
        let g_alpha = (dt * 8.5).clamp(0.0, 1.0);
        self.gyro_x += (read_gyro_x() - self.gyro_x) * g_alpha;
        self.gyro_y += (read_gyro_y() - self.gyro_y) * g_alpha;

        if self.launch_anim > 0.0 {
            self.launch_anim += dt * 2.4;
            if self.launch_anim >= 1.0 {
                self.launch_anim = 0.0;
                self.swipe_progress = 0.0;
                self.tilt_x = 0.0;
                // New top card starts dormant flat on the stack and glows/rises smoothly into summoning mode
                self.awaken_anim = 0.0;
            }
        } else if self.is_my_channel_turn() {
            self.awaken_anim = (self.awaken_anim + dt * 1.45).min(1.0);
        } else {
            self.awaken_anim = (self.awaken_anim - dt * 2.4).max(0.0);
        }
        if self.commit_flash > 0.0 {
            self.commit_flash = (self.commit_flash - dt * 2.2).max(0.0);
        }

        // If connected over Iroh but still waiting for Host Welcome (e.g. Host tab was briefly asleep),
        // gently re-send Join every 2.5s so the handshake never stalls.
        if self.onboarding && self.is_connected() && self.elapsed_sec - self.last_join_retry_sec >= 2.5 {
            self.last_join_retry_sec = self.elapsed_sec;
            let handle = {
                let t = self.handle_edit.text.trim();
                if t.is_empty() {
                    format!(
                        "ADEPT_{}",
                        &self.my_player_id[self.my_player_id.len().saturating_sub(4)..].to_uppercase()
                    )
                } else {
                    t.to_string()
                }
            };
            self.send_msg(&ClientMsg::Join {
                player_id: self.my_player_id.clone(),
                name: handle,
                avatar: self.selected_avatar,
            });
        }

        (self.swipe_progress - prev_prog).abs() > 0.004
            || (self.commit_flash - prev_flash).abs() > 0.01
    }
}

fn setup(s: &mut PhoneAppState, waker: Waker) {
    let waker_interval = waker.clone();
    s.net.borrow_mut().waker = Some(waker);
    gyro_init();

    // Keep polling Iroh incoming HostMsg::Welcome even if the Phone tab is briefly backgrounded.
    if let Some(win) = web_sys::window() {
        let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            waker_interval();
        });
        let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            250,
        );
        cb.forget();
    }

    // Auto-reconnect if we already have a ticket and a saved handle from this session
    if !s.ticket.is_empty() && load_session_str(STORAGE_NAME).is_some_and(|n| !n.trim().is_empty()) {
        s.connect_now();
    }
}

fn poll(s: &mut PhoneAppState, _clock_secs: f64, _tx: &mut Tx) -> bool {
    s.poll_network()
}

fn on_key(s: &mut PhoneAppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.text_focused() {
        return false;
    }
    match &ev.key {
        Key::Escape if s.show_rules => {
            s.show_rules = false;
            true
        }
        Key::Text(t) if t == "?" => {
            s.show_rules = !s.show_rules;
            true
        }
        _ => false,
    }
}

/// WASM entry point — boots the 100% pure Rune + Relic Phone Controller.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&JsValue::from_str(&format!(
            "decadence-phone panic: {info}"
        )));
    }));

    let spec = AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Decadence Rune // Phone", (390.0, 844.0), PhoneAppState::default, ui::view)
    };

    let mut post = PostProcessConfig::default();
    post.bloom.enabled = false;
    post.ssao.enabled = false;
    post.fxaa = false;

    App::new(spec)
        .with_relic_config(
            RelicConfig::new()
                // 1× MSAA with bloom/SSAO/FXAA disabled keeps mobile WebGPU fast while
                // preserving Relic's standard present_scene blit pipeline.
                .formats(TargetFormats {
                    samples: 1,
                    ..TargetFormats::default()
                })
                .post_processing(Some(post))
                .on_tick(|s: &mut PhoneAppState, dt: f32| {
                    s.step_physics(dt);
                })
                .is_animating(|_s: &PhoneAppState| true)
                .on_frame(move |s: &mut PhoneAppState, frame: &mut RelicFrame<'_>| {
                    let dev = frame.device();
                    // Avoid Relic 625eccc WebGPU RenderBundle StencilReadOnly validation mismatch
                    let renderer = frame.pool_mut().viewport_mut(dev, 0).renderer_mut();
                    if renderer.render_bundles() {
                        renderer.set_render_bundles(false);
                    }
                    if renderer.depth_prepass() {
                        renderer.set_depth_prepass(false);
                    }

                    let (px_w, px_h) = frame.slot_pixel_size(0).unwrap_or((390, 844));
                    let aspect = px_w as f32 / px_h.max(1) as f32;

                    let deck_remaining = s
                        .snapshot
                        .as_ref()
                        .map(|sn| sn.deck_remaining)
                        .unwrap_or(36);

                    let params = SceneParams {
                        onboarding: s.onboarding,
                        selected_avatar: s.selected_avatar,
                        mode: s.current_mode(),
                        time: s.elapsed_sec,
                        is_my_turn: s.is_my_channel_turn(),
                        deck_remaining,
                        swipe_progress: s.swipe_progress,
                        tilt_x: s.tilt_x,
                        gyro_x: s.gyro_x,
                        gyro_y: s.gyro_y,
                        launch_anim: s.launch_anim,
                        awaken_anim: s.awaken_anim,
                        commit_flash: s.commit_flash,
                        volunteering: s.volunteering,
                        aspect,
                    };

                    let (scene, camera) = build_phone_scene(&s.assets, &params);
                    frame.present_scene(0, &scene, &camera, Some(post));

                    // Only rebuild 2D Rune UI when quantized CH_SYNC % or commit flash actually changes
                    let sync_pct = (s.swipe_progress * 50.0) as u32;
                    let flash_q = (s.commit_flash * 12.0) as u32;
                    let ui_sig = (sync_pct << 8) | (flash_q << 1) | (s.dragging as u32);
                    if ui_sig != s.last_ui_sig {
                        s.last_ui_sig = ui_sig;
                        frame.invalidate_ui();
                    }
                }),
        )
        .run();
}

// === Browser interop helpers (hash, sessionStorage, vibrate) ===

fn parse_join_ticket() -> String {
    let Some(win) = web_sys::window() else {
        return String::new();
    };
    let Ok(hash) = win.location().hash() else {
        return String::new();
    };
    if let Some(rest) = hash.strip_prefix("#join=") {
        percent_decode(rest.trim())
    } else {
        String::new()
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn load_session_str(key: &str) -> Option<String> {
    web_sys::window()?
        .session_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

fn save_session_str(key: &str, val: &str) {
    if let Some(Ok(Some(storage))) = web_sys::window().map(|w| w.session_storage()) {
        let _ = storage.set_item(key, val);
    }
}

fn get_or_create_player_id() -> String {
    if let Some(id) = load_session_str(STORAGE_PLAYER_ID) {
        if !id.is_empty() {
            return id;
        }
    }
    let mut bytes = [0u8; 6];
    #[cfg(target_arch = "wasm32")]
    {
        let _ = getrandom::fill(&mut bytes);
    }
    let mut hex = String::with_capacity(12);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    let id = format!("adept-{hex}");
    save_session_str(STORAGE_PLAYER_ID, &id);
    id
}

#[wasm_bindgen(inline_js = r#"
let _gx = 0.0;
let _gy = 0.0;
let _gyroBound = false;
let _gyroPermAsked = false;

function _bindGyro() {
  if (_gyroBound || typeof window === 'undefined') return;
  _gyroBound = true;
  window.addEventListener('deviceorientation', (e) => {
    if (typeof e.gamma === 'number' && isFinite(e.gamma)) {
      _gx = Math.max(-1, Math.min(1, e.gamma / 34.0));
    }
    if (typeof e.beta === 'number' && isFinite(e.beta)) {
      // Center around natural ~45 deg phone holding pitch
      _gy = Math.max(-1, Math.min(1, (e.beta - 45.0) / 36.0));
    }
  }, { passive: true });
}

export function gyro_init() {
  try {
    if (typeof DeviceOrientationEvent !== 'undefined' && typeof DeviceOrientationEvent.requestPermission !== 'function') {
      _bindGyro();
    }
  } catch (_) {}
}

export function gyro_request_permission() {
  try {
    if (_gyroBound) return;
    if (typeof DeviceOrientationEvent !== 'undefined' && typeof DeviceOrientationEvent.requestPermission === 'function') {
      if (_gyroPermAsked) return;
      _gyroPermAsked = true;
      DeviceOrientationEvent.requestPermission()
        .then((res) => { if (res === 'granted') _bindGyro(); })
        .catch(() => {});
    } else {
      _bindGyro();
    }
  } catch (_) {}
}

export function read_gyro_x() { return _gx; }
export function read_gyro_y() { return _gy; }

export function safe_vibrate(ms) {
  try {
    if (typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
      navigator.vibrate(ms);
    }
  } catch (_) {}
}
"#)]
extern "C" {
    fn gyro_init();
    fn gyro_request_permission();
    fn read_gyro_x() -> f32;
    fn read_gyro_y() -> f32;
    fn safe_vibrate(ms: u32);
}

pub(crate) fn trigger_browser_vibrate(ms: u32) {
    safe_vibrate(ms);
}

fn format_event(ev: &GameEvent) -> String {
    match ev {
        GameEvent::PlayerJoined { player } => format!("ADEPT_JOINED // {}", player.name),
        GameEvent::PlayerReconnected { player_id } => format!("ADEPT_RECONNECTED // {player_id}"),
        GameEvent::PlayerProfileUpdated { player } => format!("PROFILE_SYNC // {}", player.name),
        GameEvent::PlayerLeft { player_id } => format!("SIGNAL_LOST // {player_id}"),
        GameEvent::VolunteerPulsed { active, .. } => {
            if *active {
                "CONDUIT_PULSE // VOLUNTEER_ACTIVE".to_string()
            } else {
                "CONDUIT_PULSE // STANDBY".to_string()
            }
        }
        GameEvent::ModeChanged { mode } => format!("MODE_SHIFT // {}", mode.label().to_uppercase()),
        GameEvent::AeonStarted {
            aeon_number, mode, ..
        } => format!(
            "AEON_{aeon_number:02}_INIT // {}",
            mode.label().to_uppercase()
        ),
        GameEvent::RoundStarted { round_number, .. } => {
            format!("ROUND_{round_number:02} // CHANNEL_SET_1")
        }
        GameEvent::Set1CardPlaced { station, card, .. } => {
            let info = station.info();
            format!(
                "ST_0{} {} // {} [{}]",
                station.number(),
                info.domain_lord.to_uppercase(),
                card,
                info.charge
            )
        }
        GameEvent::Set2CardRevealed { card, order, .. } => {
            format!("SET_2 [{order}/5] // REVEALED {card}")
        }
        GameEvent::StationChoiceRequired { card, .. } => {
            format!("AMBIGUOUS_PAIR // CHOOSE PYLON FOR {card}")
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
                format!(
                    "SYZYGY {}::{} {} // {}+{} = +{score}",
                    syz.high,
                    syz.low,
                    syz.name.to_uppercase(),
                    set1_card,
                    set2_card
                )
            } else {
                format!(
                    "PAIR_LOCK ST_0{} // {}+{} = +{score}",
                    station.number(),
                    set1_card,
                    set2_card
                )
            }
        }
        GameEvent::Set2CardUnmatched { card, .. } => format!("UNMATCHED // {card} -> VOID"),
        GameEvent::ConduitPassed { .. } => "CONDUIT_TRANSFERRED // NEXT_ADEPT".to_string(),
        GameEvent::RoundSucceeded {
            summary,
            new_angelic_index,
            ..
        } => format!(
            "ROUND_CLEAR +{} // AEON_IDX {new_angelic_index}",
            summary.round_score
        ),
        GameEvent::AeonConcluded { record } => format!(
            "INVOKED {} // {} [{}]",
            record.invoked_demon.mesh_code.to_uppercase(),
            record.invoked_demon.name.to_uppercase(),
            record.invoked_demon.net_span_label
        ),
        GameEvent::ReturnedToLobby => "RETURNED_TO_LOBBY // STANDBY".to_string(),
    }
}
