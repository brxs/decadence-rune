//! 100% pure Rune UI overlay for the Decadence Rune Phone 3D Controller.

use decadence_core::deck::GameMode;
use decadence_core::game::GamePhase;
use decadence_core::lore::StationId;
use decadence_core::protocol::AvatarId;
use relic_rune::prelude::*;
use rune::{Phase, ScrollSpec, TextStyle, edit_access, spacer, text_input};

use crate::PhoneAppState;

const AVATARS: [(u8, &str, &str); 6] = [
    (0, "01 // HANGED_NODE", "01 HANGED"),
    (1, "02 // ASTROLABE_GYRO", "02 GYRO"),
    (2, "03 // OPTIC_PYRAMID", "03 OPTIC"),
    (3, "04 // DUAL_HELIX_SIG", "04 HELIX"),
    (4, "05 // SPLIT_CAPACITOR", "05 CAPACITOR"),
    (5, "06 // OWL_DRONE_RADAR", "06 OWL_DRONE"),
];

#[derive(Clone, Copy)]
struct PhoneTheme {
    panel: Color,
    panel_dark: Color,
    accent: Color,
    accent_dim: Color,
    accent_faint: Color,
    accent_fill: Color,
    text: Color,
    muted: Color,
    err: Color,
    err_bg: Color,
}

impl PhoneTheme {
    fn for_mode(mode: GameMode) -> Self {
        match mode {
            GameMode::Decadence => Self {
                panel: rune_srgb_color(0x030c07, 0.86),
                panel_dark: rune_srgb_color(0x020805, 0.92),
                accent: rune_srgb_color(0x00ff66, 1.0),
                accent_dim: rune_srgb_color(0x00ff66, 0.30),
                accent_faint: rune_srgb_color(0x00ff66, 0.10),
                accent_fill: rune_srgb_color(0x00ff66, 0.20),
                text: rune_srgb_color(0xc8ffe0, 1.0),
                muted: rune_srgb_color(0x5aa378, 1.0),
                err: rune_srgb_color(0xff5566, 1.0),
                err_bg: rune_srgb_color(0xff2040, 0.14),
            },
            GameMode::Subdecadence => Self {
                panel: rune_srgb_color(0x120407, 0.88),
                panel_dark: rune_srgb_color(0x0c0204, 0.94),
                accent: rune_srgb_color(0xff2040, 1.0),
                accent_dim: rune_srgb_color(0xff2040, 0.34),
                accent_faint: rune_srgb_color(0xff2040, 0.12),
                accent_fill: rune_srgb_color(0xff2040, 0.22),
                text: rune_srgb_color(0xffd6dc, 1.0),
                muted: rune_srgb_color(0xb05a68, 1.0),
                err: rune_srgb_color(0xff8090, 1.0),
                err_bg: rune_srgb_color(0xff2040, 0.20),
            },
        }
    }
}

#[inline]
fn mono(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).mono()
}

/// Root Rune view: full-screen Relic 3D viewport + floating CRT cyber-occult HUD.
pub fn view(s: &PhoneAppState, _cx: &mut Cx<PhoneAppState>) -> El {
    let mode = s.current_mode();
    let th = PhoneTheme::for_mode(mode);

    // Full-screen 3D viewport with unified touch/mouse swipe-up & volunteer-hold gesture
    let viewport = viewport_slot::<PhoneAppState>(0)
        .key("phone-3d")
        .into_el()
        .w_full()
        .h_full()
        .cursor(Cursor::Grab)
        .on_drag(|state: &mut PhoneAppState, d: &mut rune::Drag, tx: &mut rune::Tx| {
            match d.phase {
                Phase::Down => state.on_drag_down(),
                Phase::Move => state.on_drag_move(d.dx, d.dy, d.w, d.h),
                Phase::Up => {
                    if d.cancelled() {
                        state.on_drag_cancel();
                    } else if state.on_drag_up() {
                        tx.haptic(rune::Haptic::Impact(rune::ImpactStrength::Medium));
                        crate::trigger_browser_vibrate(40);
                    }
                }
            }
        });

    let mut root = el()
        .key("phone-root")
        .w_full()
        .h_full()
        .fill(rune_srgb_color(
            if mode == GameMode::Subdecadence {
                0x080203
            } else {
                0x020604
            },
            1.0,
        ))
        .child(viewport);

    // Brief phosphor flash overlay when committing a channeled card
    if s.commit_flash > 0.02 {
        root = root.child(
            el().key("commit-flash")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(th.accent.alpha((s.commit_flash * 0.32).clamp(0.0, 0.35)))
                ,
        );
    }

    // Outer thin CRT frame border
    root = root.child(
        el().key("crt-frame")
            .pin(Some(6.0), Some(6.0), Some(6.0), Some(6.0))
            .radius(12.0)
            .border(1.0, th.accent_dim)
            ,
    );

    // Top HUD bar (Status Strip + Action Banner)
    root = root.child(build_top_bar(s, &th));

    // Floating live CH_SYNC telemetry badge during upward swipe
    if !s.onboarding && s.is_my_channel_turn() && s.swipe_progress > 0.04 {
        root = root.child(build_sync_telemetry(s, &th));
    }

    // Bottom zone: contextual panel + event ticker
    root = root.child(build_bottom_zone(s, &th));

    // Scrollable "?" Field Manual / Rules Modal
    if s.show_rules {
        root = root.child(build_rules_modal(&th));
    }

    root
}

fn build_top_bar(s: &PhoneAppState, th: &PhoneTheme) -> El {
    let aeon_idx = s.snapshot.as_ref().map(|sn| sn.aeon_angelic_index).unwrap_or(0);
    let mode_label = match s.current_mode() {
        GameMode::Decadence => "DEC [10]",
        GameMode::Subdecadence => "SUB [9]",
    };
    let phase_short = s.phase_short_label();

    let (link_text, link_is_err) = if s.is_connected() {
        ("LINK_OK", false)
    } else if s.net_status().starts_with("disconnected") {
        ("ERR", true)
    } else if s.net_status() == "connecting" {
        ("SYNC..", false)
    } else {
        ("WAIT", false)
    };

    let status_strip = occlude_orbit(
        row()
            .key("status-strip")
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .items_center()
            .justify_between()
            .radius(6.0)
            .fill(th.panel)
            .border(1.0, th.accent_dim)
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(stat_chip("IDX", &aeon_idx.to_string(), th))
                    .child(stat_chip("MODE", mode_label, th))
                    .child(stat_chip("PH", phase_short, th)),
            )
            .child(
                row()
                    .gap(5.0)
                    .items_center()
                    .child(
                        row()
                            .key("btn-rules")
                            .px(6.0)
                            .py(2.5)
                            .radius(4.0)
                            .fill(if s.show_rules { th.accent_fill } else { th.accent_faint })
                            .border(1.0, th.accent)
                            .cursor(Cursor::Pointer)
                            .on_press(|st: &mut PhoneAppState| {
                                st.show_rules = !st.show_rules;
                            })
                            .child(text("?").font(mono(10.5, 700.0)).color(th.accent)),
                    )
                    .child(
                        row()
                            .px(5.5)
                            .py(2.5)
                            .radius(4.0)
                            .fill(if link_is_err { th.err_bg } else { th.accent_faint })
                            .border(1.0, if link_is_err { th.err } else { th.accent_dim })
                            .child(
                                text(link_text)
                                    .font(mono(9.5, 700.0))
                                    .color(if link_is_err { th.err } else { th.accent }),
                            ),
                    ),
            ),
    );

    let (banner_text, banner_active) = s.action_banner_copy();
    let round_num = s.snapshot.as_ref().map(|sn| sn.round_number).unwrap_or(0);
    let cards_in_round = s
        .snapshot
        .as_ref()
        .map(|sn| sn.cards_channeled_in_round)
        .unwrap_or(0);
    let counter_str = format!("R{round_num:02}·{cards_in_round:02}/10");

    let action_banner = row()
        .key("action-banner")
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(6.0)
        .items_center()
        .justify_between()
        .radius(6.0)
        .fill(th.panel)
        .border(1.0, if banner_active { th.accent } else { th.accent_dim })
        .child(
            text(banner_text)
                .font(mono(11.0, 700.0))
                .color(if banner_active { th.accent } else { th.muted }),
        )
        .child(
            text(counter_str)
                .font(mono(10.5, 600.0))
                .color(if banner_active { th.accent } else { th.muted }),
        );

    col()
        .key("top-bar")
        .pin(Some(12.0), Some(14.0), Some(12.0), None)
        .gap(6.0)
        .child(status_strip)
        .child(action_banner)
}

fn stat_chip(label: &str, value: &str, th: &PhoneTheme) -> El {
    row()
        .gap(3.0)
        .items_center()
        .child(text(label).font(mono(9.5, 500.0)).color(th.muted))
        .child(text(value).font(mono(9.5, 700.0)).color(th.accent))
}

fn build_sync_telemetry(s: &PhoneAppState, th: &PhoneTheme) -> El {
    let pct = s.swipe_progress.clamp(0.0, 1.0);
    let bar_w = (122.0 * pct).max(2.0);
    let ready = pct >= 0.72;

    col()
        .key("sync-telemetry")
        .pin(None, Some(180.0), Some(16.0), None)
        .w(144.0)
        .padding(9.0)
        .gap(4.0)
        .radius(6.0)
        .fill(th.panel_dark)
        .border(1.0, th.accent)
        
        .child(
            text(format!("CH_SYNC {:.2}", pct))
                .font(mono(12.0, 700.0))
                .color(th.accent),
        )
        .child(
            text(if ready {
                "// RELEASE_TO_COMMIT"
            } else {
                "// INVOKING..."
            })
            .font(mono(9.5, 600.0))
            .color(th.text),
        )
        .child(
            row()
                .w(124.0)
                .h(6.0)
                .radius(2.0)
                .fill(th.accent_faint)
                .border(1.0, th.accent_dim)
                .child(el().w(bar_w).h(4.0).fill(th.accent)),
        )
}

fn build_bottom_zone(s: &PhoneAppState, th: &PhoneTheme) -> El {
    let mut zone = col()
        .key("bottom-zone")
        .pin(Some(12.0), None, Some(12.0), Some(14.0))
        .gap(7.0);

    if s.onboarding {
        zone = zone.child(build_onboarding_panel(s, th));
    } else if let Some(snap) = &s.snapshot {
        let is_active = snap.active_player_id.as_deref() == Some(s.my_player_id.as_str());
        match &snap.phase {
            GamePhase::AwaitingStationChoice {
                card,
                candidates,
                default_station,
            } if is_active => {
                zone = zone.child(build_station_choice_panel(
                    snap,
                    *card,
                    candidates,
                    *default_station,
                    th,
                ));
            }
            GamePhase::AwaitingPassConduit if is_active => {
                zone = zone.child(build_pass_conduit_panel(s, snap, th));
            }
            GamePhase::RoundComplete => {
                zone = zone.child(build_round_complete_panel(snap, th));
            }
            GamePhase::AeonConcluded => {
                if let Some(rec) = &snap.oracle_record {
                    zone = zone.child(build_demon_panel(rec, th));
                }
            }
            _ => {}
        }
    }

    // Bottom event ticker
    let ticker = occlude_orbit(
        row()
            .key("event-ticker")
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(4.0)
            .radius(6.0)
            .fill(th.panel)
            .border(1.0, th.accent_dim)
            .child(text(">").font(mono(11.0, 700.0)).color(th.accent))
            .child(
                text(&s.last_event_text)
                    .font(mono(11.0, 500.0))
                    .color(th.text),
            ),
    );

    zone.child(ticker)
}

fn build_onboarding_panel(s: &PhoneAppState, th: &PhoneTheme) -> El {
    let av_idx = s.selected_avatar.as_u8() as usize;
    let (_, av_code, _) = AVATARS[av_idx.min(5)];
    let ticket_label = if s.ticket.is_empty() {
        "NO_TICKET_IN_HASH"
    } else {
        "IROH_TICKET_OK"
    };
    let status = s.net_status();
    let connecting = status == "connecting" || (s.onboarding && status == "connected");
    let stage = s.net_stage();
    let err_msg = s.last_error();

    let mut panel = col()
        .key("panel-onboarding")
        .w_full()
        .padding(12.0)
        .gap(9.0)
        .radius(8.0)
        .fill(th.panel)
        .border(1.0, th.accent)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .pb(5.0)
                .child(
                    text("ADEPT_SELECTION // RELIC_LINK")
                        .font(mono(11.0, 700.0))
                        .color(th.accent),
                )
                .child(
                    text(ticket_label)
                        .font(mono(10.0, 500.0))
                        .color(th.muted),
                ),
        )
        // Avatar cycler (< 01 // HANGED_NODE >)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .key("btn-av-prev")
                        .px(11.0)
                        .py(6.0)
                        .radius(5.0)
                        .fill(th.accent_faint)
                        .border(1.0, th.accent)
                        .cursor(Cursor::Pointer)
                        .on_press(|st: &mut PhoneAppState| st.cycle_avatar(-1))
                        .child(text("<").font(mono(12.0, 700.0)).color(th.accent)),
                )
                .child(
                    text(av_code)
                        .font(mono(12.5, 700.0))
                        .color(th.accent),
                )
                .child(
                    row()
                        .key("btn-av-next")
                        .px(11.0)
                        .py(6.0)
                        .radius(5.0)
                        .fill(th.accent_faint)
                        .border(1.0, th.accent)
                        .cursor(Cursor::Pointer)
                        .on_press(|st: &mut PhoneAppState| st.cycle_avatar(1))
                        .child(text(">").font(mono(12.0, 700.0)).color(th.accent)),
                ),
        );

    // 2 rows x 3 avatar quick-select pills
    let row1 = build_avatar_pill_row(&AVATARS[0..3], s.selected_avatar, th);
    let row2 = build_avatar_pill_row(&AVATARS[3..6], s.selected_avatar, th);
    panel = panel.child(col().w_full().gap(5.0).child(row1).child(row2));

    // Handle text input
    let handle_box = row()
        .key("handle-input-box")
        .w_full()
        .px(10.0)
        .py(8.0)
        .radius(6.0)
        .fill(rune_srgb_color(0x000000, 0.72))
        .border(1.0, th.accent_dim)
        .child(
            text_input(&s.handle_edit, mono(13.0, 600.0))
                .key("handle-input")
                .w_full()
                .single_line()
                .max_len(18)
                .placeholder("ENTER ADEPT HANDLE...", th.muted)
                .color(th.accent)
                .on_edit(edit_access(|st: &mut PhoneAppState| &mut st.handle_edit))
                .on_submit(|st: &mut PhoneAppState, tx: &mut rune::Tx| {
                    tx.blur();
                    st.connect_now();
                }),
        );
    panel = panel.child(handle_box);

    if let Some(err) = err_msg {
        panel = panel.child(
            row()
                .key("onboarding-error")
                .w_full()
                .px(8.0)
                .py(6.0)
                .radius(4.0)
                .fill(th.err_bg)
                .border(1.0, th.err)
                .child(text(err).font(mono(10.5, 500.0)).color(th.err)),
        );
    }

    let btn_label = if connecting {
        if stage.is_empty() {
            "JACKING IN // IROH_HANDSHAKE...".to_string()
        } else {
            format!("JACKING IN // {stage}...")
        }
    } else if s.last_error().is_some() {
        "RETRY // JACK IN".to_string()
    } else {
        "JACK IN // CONNECT".to_string()
    };

    let jack_in_btn = row()
        .key("btn-jack-in")
        .w_full()
        .py(11.0)
        .center()
        .items_center()
        .radius(6.0)
        .fill(if connecting {
            th.accent_faint
        } else {
            th.accent_fill
        })
        .border(1.0, th.accent)
        .cursor(if connecting {
            Cursor::Default
        } else {
            Cursor::Pointer
        })
        .on_press(|st: &mut PhoneAppState, tx: &mut rune::Tx| {
            tx.blur();
            if st.net_status() != "connecting" {
                st.connect_now();
            }
        })
        .child(text(btn_label).font(mono(12.5, 700.0)).color(th.accent));

    occlude_orbit(panel.child(jack_in_btn))
}

fn build_avatar_pill_row(
    items: &[(u8, &str, &str)],
    selected: AvatarId,
    th: &PhoneTheme,
) -> El {
    let mut r = row().w_full().gap(5.0);
    for &(id, _, short) in items {
        let is_sel = selected.as_u8() == id;
        r = r.child(
            row()
                .key(format!("av-pill-{id}"))
                .grow(1.0)
                .py(6.0)
                .px(4.0)
                .center()
                .items_center()
                .radius(5.0)
                .fill(if is_sel {
                    th.accent_fill
                } else {
                    th.accent_faint
                })
                .border(1.0, if is_sel { th.accent } else { th.accent_dim })
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut PhoneAppState| st.select_avatar(id))
                .child(
                    text(short)
                        .font(mono(9.5, if is_sel { 700.0 } else { 500.0 }))
                        .color(if is_sel { th.accent } else { th.text }),
                ),
        );
    }
    r
}

fn build_station_choice_panel(
    snap: &decadence_core::protocol::GameSnapshot,
    card: decadence_core::deck::Card,
    candidates: &[StationId],
    default_station: StationId,
    th: &PhoneTheme,
) -> El {
    let mut list = col().w_full().gap(7.0);
    for &st in candidates {
        let info = st.info();
        let st_num = st.number();
        let existing = snap.stations[st.index()]
            .set1_card
            .map(|c| c.to_string())
            .unwrap_or_default();
        let is_def = st == default_station;

        list = list.child(
            row()
                .key(format!("station-choice-{st_num}"))
                .w_full()
                .px(11.0)
                .py(9.0)
                .gap(8.0)
                .items_center()
                .justify_between()
                .radius(6.0)
                .fill(rune_srgb_color(0x000000, 0.62))
                .border(1.0, if is_def { th.accent } else { th.accent_dim })
                .cursor(Cursor::Pointer)
                .on_press(move |state: &mut PhoneAppState| {
                    state.choose_station(st_num);
                })
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(format!(
                                "ST_0{} // +{} {}",
                                st_num,
                                info.charge,
                                info.domain_lord.to_uppercase()
                            ))
                            .font(mono(12.0, 700.0))
                            .color(th.accent),
                        )
                        .child(
                            text(format!(
                                "{} ({}) · SET-1: {}",
                                info.name, info.direction, existing
                            ))
                            .font(mono(10.0, 500.0))
                            .color(th.muted),
                        ),
                )
                .child(
                    row()
                        .px(8.0)
                        .py(4.0)
                        .radius(4.0)
                        .border(1.0, th.accent)
                        .child(text("PAIR").font(mono(10.5, 700.0)).color(th.accent)),
                ),
        );
    }

    occlude_orbit(
        col()
            .key("panel-station")
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(8.0)
            .fill(th.panel)
            .border(1.0, th.accent)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        text("AMBIGUOUS PAIR // CHOOSE PYLON")
                            .font(mono(11.0, 700.0))
                            .color(th.accent),
                    )
                    .child(
                        text(format!("CARD {card}"))
                            .font(mono(11.0, 700.0))
                            .color(th.text),
                    ),
            )
            .child(list),
    )
}

fn build_pass_conduit_panel(
    s: &PhoneAppState,
    snap: &decadence_core::protocol::GameSnapshot,
    th: &PhoneTheme,
) -> El {
    let mut list = col().w_full().gap(7.0);
    for p in snap.players.iter().filter(|p| p.connected) {
        let is_self = p.id == s.my_player_id;
        let av_idx = p.avatar.as_u8() as usize;
        let (_, av_code, _) = AVATARS[av_idx.min(5)];
        let pid = p.id.clone();
        let vol = p.volunteering;

        list = list.child(
            row()
                .key(format!("conduit-{}", p.id))
                .w_full()
                .px(11.0)
                .py(9.0)
                .gap(8.0)
                .items_center()
                .justify_between()
                .radius(6.0)
                .fill(if vol {
                    th.accent_fill
                } else {
                    rune_srgb_color(0x000000, 0.60)
                })
                .border(1.0, if vol { th.accent } else { th.accent_dim })
                .cursor(Cursor::Pointer)
                .on_press(move |state: &mut PhoneAppState| {
                    state.pass_conduit(pid.clone());
                })
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(if is_self {
                                format!("{} (YOU)", p.name)
                            } else {
                                p.name.clone()
                            })
                            .font(mono(12.0, 700.0))
                            .color(th.accent),
                        )
                        .child(
                            text(format!("{} · {} CHANNELED", av_code, p.cards_channeled))
                                .font(mono(10.0, 500.0))
                                .color(th.muted),
                        ),
                )
                .child(
                    row()
                        .px(8.0)
                        .py(4.0)
                        .radius(4.0)
                        .fill(if vol { th.accent_fill } else { th.accent_faint })
                        .border(1.0, th.accent)
                        .child(
                            text(if vol { "VOLUNTEER" } else { "PASS" })
                                .font(mono(10.5, 700.0))
                                .color(th.accent),
                        ),
                ),
        );
    }

    occlude_orbit(
        col()
            .key("panel-conduit")
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(8.0)
            .fill(th.panel)
            .border(1.0, th.accent)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        text("PASS THE CONDUIT")
                            .font(mono(11.5, 700.0))
                            .color(th.accent),
                    )
                    .child(
                        text("SELECT NEXT ADEPT")
                            .font(mono(10.0, 500.0))
                            .color(th.muted),
                    ),
            )
            .child(list),
    )
}

fn build_round_complete_panel(
    snap: &decadence_core::protocol::GameSnapshot,
    th: &PhoneTheme,
) -> El {
    let (badge, details) = if let Some(r) = &snap.last_round_summary {
        (
            format!("+{} PTS", r.round_score),
            format!(
                "Pairs: +{} · Unpaired: {} · AEON_IDX: {} ({}). Awaiting Host for Round {}.",
                r.pairs_score,
                r.unpaired_penalty,
                snap.aeon_angelic_index,
                snap.angelic_readout.order,
                snap.round_number + 1
            ),
        )
    } else {
        (
            "CLEAR".to_string(),
            "Awaiting Host to initiate next round...".to_string(),
        )
    };

    occlude_orbit(
        col()
            .key("panel-round")
            .w_full()
            .padding(12.0)
            .gap(6.0)
            .radius(8.0)
            .fill(th.panel)
            .border(1.0, th.accent)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        text("ROUND COMPLETE")
                            .font(mono(12.0, 700.0))
                            .color(th.accent),
                    )
                    .child(text(badge).font(mono(11.5, 700.0)).color(th.accent)),
            )
            .child(text(details).font(mono(10.5, 500.0)).color(th.text)),
    )
}

fn build_demon_panel(
    rec: &decadence_core::game::OracleRecord,
    th: &PhoneTheme,
) -> El {
    let d = &rec.invoked_demon;
    let subtitle = format!(
        "{} — {}{}",
        d.title,
        d.class_label,
        if rec.termination_without_loss {
            " [TERMINATION WITHOUT LOSS]"
        } else {
            ""
        }
    );

    occlude_orbit(
        col()
            .key("panel-demon")
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(8.0)
            .fill(th.panel_dark)
            .border(1.0, th.accent)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        text("PANDEMONIUM MATRIX // INVOCATION")
                            .font(mono(10.5, 700.0))
                            .color(th.accent),
                    )
                    .child(
                        text(format!("SPAN {}", d.net_span_label))
                            .font(mono(10.5, 700.0))
                            .color(th.muted),
                    ),
            )
            .child(
                text(format!(
                    "{} // {}",
                    d.mesh_code.to_uppercase(),
                    d.name.to_uppercase()
                ))
                .font(mono(17.0, 800.0))
                .color(th.accent),
            )
            .child(text(subtitle).font(mono(10.5, 500.0)).color(th.text))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(demon_cell(
                        "FINAL AEON_IDX",
                        &format!(
                            "{} (ROOT {})",
                            rec.final_angelic_index, rec.angelic_readout.digital_root
                        ),
                        th,
                    ))
                    .child(demon_cell(
                        "TERMINATING SCORE",
                        &rec.terminating_round_score.to_string(),
                        th,
                    )),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(demon_cell("AOE ORDER", &rec.angelic_readout.order, th))
                    .child(demon_cell(
                        "ROUNDS SURVIVED",
                        &format!("{} / {}", rec.rounds_survived, rec.total_rounds),
                        th,
                    )),
            ),
    )
}

fn demon_cell(k: &str, v: &str, th: &PhoneTheme) -> El {
    col()
        .grow(1.0)
        .padding(7.0)
        .gap(2.0)
        .radius(4.0)
        .fill(rune_srgb_color(0x000000, 0.50))
        .border(1.0, th.accent_dim)
        .child(text(k).font(mono(9.0, 600.0)).color(th.muted))
        .child(text(v).font(mono(10.5, 700.0)).color(th.text))
}

fn build_rules_modal(th: &PhoneTheme) -> El {
    let body = col()
        .key("rules-scroll-body")
        .w_full()
        .gap(10.0)
        .child(rule_section(
            "01 // THE RITUAL (10 CARDS PER ROUND)",
            "SET-1 (Cards 1-5): Channel 5 cards onto the 5 Atlantean Cross Pylons (Nunnil Ixor, Domu Loguhn, Hummpa Taddum, Sattar Trixus, Metaka Metaka).\nSET-2 (Cards 6-10): Each revealed card pairs with any unpaired Set-1 card summing to 10 (Decadence) or 9 (Subdecadence).",
            th,
        ))
        .child(rule_section(
            "02 // SCORING & DEMON INVOCATION",
            "Paired cards score +|a - b| (e.g. 9+1 = +8, 8+2 = +6, 7+3 = +4, 6+4 = +2, 5+5 = +0).\nUnpaired Set-1 cards penalize -value. Unmatched Set-2 cards score 0.\nNet Round > 0: Adds to AEON_IDX and advances to next round.\nNet Round <= 0: Seals the Aeon and invokes Pandemonium Matrix Mesh-(-score) (0 = Mesh-00 Lurgo: Termination Without Loss).",
            th,
        ))
        .child(rule_section(
            "03 // SUBDECADENCE (9-SUM SYZYGIES)",
            "40-card pack adds 4 Queens (value 0). Pairs sum to 9, activating the 5 CCRU Numogram Syzygies: 9::0 Uttunul (Plex), 8::1 Murrumur (Surge), 7::2 Oddubb (Hold), 6::3 Djynxx (Warp), 5::4 Katak (Sink).",
            th,
        ))
        .child(rule_section(
            "04 // PHONE CONTROLLER",
            "• YOUR TURN: Swipe UP across the 3D card stack past CH_SYNC 0.72 to channel and launch a card onto the Host altar.\n• OFF-TURN: Press & HOLD the 3D deck to pulse a Volunteer signal on the Host table.\n• CONDUIT: After channeling, choose the next Adept to receive the conduit.\n• KEYS: '?' toggles Field Manual, 'Esc' closes.",
            th,
        ));

    let modal_card = occlude_orbit(
        col()
            .key("rules-modal-card")
            .w_full()
            .h(540.0)
            .padding(14.0)
            .gap(10.0)
            .radius(10.0)
            .fill(th.panel_dark)
            .border(1.0, th.accent)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        text("AOE // FIELD MANUAL")
                            .font(mono(13.0, 700.0))
                            .color(th.accent),
                    )
                    .child(
                        row()
                            .key("btn-rules-close")
                            .px(9.0)
                            .py(4.0)
                            .radius(4.0)
                            .fill(th.accent_faint)
                            .border(1.0, th.accent)
                            .cursor(Cursor::Pointer)
                            .on_press(|st: &mut PhoneAppState| {
                                st.show_rules = false;
                            })
                            .child(text("CLOSE").font(mono(10.5, 700.0)).color(th.accent)),
                    ),
            )
            .child(
                col()
                    .key("rules-scroll")
                    .w_full()
                    .grow(1.0)
                    .scroll(ScrollSpec::default())
                    .child(body),
            ),
    );

    occlude_orbit(
        col()
            .key("rules-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .padding(16.0)
            .center()
            .items_center()
            .fill(rune_srgb_color(0x000000, 0.78))
            .child(spacer())
            .child(modal_card)
            .child(spacer()),
    )
}

fn rule_section(title: &str, body: &str, th: &PhoneTheme) -> El {
    col()
        .w_full()
        .padding(9.0)
        .gap(4.0)
        .radius(6.0)
        .fill(th.accent_faint)
        .border(1.0, th.accent_dim)
        .child(text(title).font(mono(11.0, 700.0)).color(th.accent))
        .child(text(body).font(mono(10.5, 500.0)).color(th.text))
}
