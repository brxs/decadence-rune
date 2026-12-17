use decadence_core::deck::GameMode;
use decadence_core::game::GamePhase;
use relic_rune::prelude::*;
use rune::{Family, ImageFilter, ScrollSpec, TextStyle, Tx};

use crate::HostAppState;

const fn mono(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).family(Family::Mono)
}

#[derive(Clone, Copy)]
struct Palette {
    accent: Color,
    accent_bright: Color,
    accent_dim: Color,
    accent_bg: Color,
    accent_bg_hover: Color,
    panel_bg: Color,
    dark_ink: Color,
    white_ink: Color,
    sub_ink: Color,
}

impl Palette {
    fn for_mode(subdecadence: bool) -> Self {
        let hex = if subdecadence { 0xFF2040 } else { 0x00FF66 };
        let bright = if subdecadence { 0xFF7A90 } else { 0x8CFFBB };
        let panel_hex = if subdecadence { 0x0B0204 } else { 0x030805 };
        Self {
            accent: rune_srgb_color(hex, 1.0),
            accent_bright: rune_srgb_color(bright, 1.0),
            accent_dim: rune_srgb_color(hex, 0.42),
            accent_bg: rune_srgb_color(hex, 0.12),
            accent_bg_hover: rune_srgb_color(hex, 0.24),
            panel_bg: rune_srgb_color(panel_hex, 0.86),
            dark_ink: rune_srgb_color(0x030604, 1.0),
            white_ink: rune_srgb_color(0xF4FFF8, 1.0),
            sub_ink: rune_srgb_color(hex, 0.78),
        }
    }
}

pub fn view(s: &HostAppState, _cx: &mut Cx<HostAppState>) -> El {
    let snap = &s.snapshot;
    let is_sub = snap.mode == GameMode::Subdecadence;
    let pal = Palette::for_mode(is_sub);

    // 1. Full-bleed Relic 3D Viewport (slot 0) with orbit + zoom
    let viewport = viewport_slot::<HostAppState>(0)
        .key("host-3d")
        .on_orbit_drag(|st, dx, dy| {
            st.scene_ctrl.orbit(dx, dy);
        })
        .on_zoom_factor(|st, factor| {
            let delta = (factor - 1.0) * 160.0;
            st.scene_ctrl.zoom(delta);
        })
        .into_el()
        .w_full()
        .h_full();

    let mut root = el()
        .w_full()
        .h_full()
        .fill(rune_srgb_color(if is_sub { 0x070203 } else { 0x030604 }, 1.0))
        .child(viewport);

    // 2. 3D-Projected Overlay Pins (Stations, Pair-Arcs, Player Nameplates)
    root = root.child(build_projection_layer(s, pal));

    // 3. Top-Left AOE Telemetry Card
    root = root.child(occlude_orbit(
        col()
            .key("hud-left-stack")
            .absolute(16.0, 16.0)
            .w(408.0)
            .gap(10.0)
            .child(build_top_left_hud(s, pal)),
    ));

    // 3b. Bottom-Left Voice Oracle Speaking Orb & Collapsible Config Panel
    root = root.child(occlude_orbit(build_bottom_left_oracle(s, pal)));

    // 4. Top-Right Collapsible QR Uplink & Lobby Control Dock
    root = root.child(occlude_orbit(build_top_right_dock(s, pal)));

    // 5. Bottom Scrolling Occult Cyber-Incantation Ticker
    root = root.child(occlude_orbit(build_bottom_ticker(s, pal)));

    // 5b. Floating Oracle Subtitle Banner (hidden while an outcome modal displays the verdict directly)
    let showing_outcome = matches!(
        snap.phase,
        GamePhase::AeonConcluded | GamePhase::RoundComplete
    );
    if !showing_outcome {
        if let Some(sub) = s.oracle.current_subtitle() {
            root = root.child(build_oracle_subtitle(sub, s.oracle.is_panel_open(), pal));
        }
    }

    // 6. Round Complete / Pandemonium Matrix Demon Invocation Modal
    if let Some(modal) = build_outcome_modal(s, pal) {
        root = root.child(occlude_orbit(modal));
    }

    // 7. AOE Field Manual / Rules Modal (`?` key or `[RULES // ?]`)
    if s.show_rules {
        root = root.child(occlude_orbit(build_rules_modal(pal)));
    }

    root
}

fn build_projection_layer(s: &HostAppState, pal: Palette) -> El {
    let mut layer = el()
        .key("projection-layer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .inert();

    for st in &s.projections.stations {
        let sign = if st.charge >= 0 {
            format!("+{}", st.charge)
        } else {
            format!("{}", st.charge)
        };
        let pin = col()
            .key(format!("pin-st-{}", st.number))
            .absolute((st.x - 84.0).max(8.0), (st.y - 34.0).max(8.0))
            .px(6.0)
            .py(3.0)
            .fill(pal.panel_bg)
            .border(1.0, pal.accent_dim)
            .child(
                text(format!("0{} [{}] {}", st.number, sign, st.name.to_uppercase()))
                    .font(mono(9.5, 600.0))
                    .color(pal.accent),
            )
            .child(
                text(format!("// {}", st.domain_lord.to_uppercase()))
                    .font(mono(8.5, 400.0))
                    .color(pal.sub_ink),
            );
        layer = layer.child(pin);

        if let (Some(ax), Some(ay), Some(score)) = (st.arc_x, st.arc_y, st.pair_score) {
            let arc_label = if let Some(syz) = &st.syzygy_name {
                format!("{syz} (+{score})")
            } else {
                format!(
                    "{}:{} = +{score} // ANGELIC_IDX",
                    st.set1.as_deref().unwrap_or(""),
                    st.set2.as_deref().unwrap_or("")
                )
            };
            let arc_pin = row()
                .key(format!("pin-arc-{}", st.number))
                .absolute((ax - 90.0).max(8.0), (ay - 12.0).max(8.0))
                .px(8.0)
                .py(3.0)
                .fill(pal.panel_bg)
                .border(1.0, pal.accent)
                .child(text(arc_label).font(mono(10.5, 700.0)).color(pal.white_ink));
            layer = layer.child(arc_pin);
        }
    }

    for z in &s.projections.numogram_zones {
        let z_pin = row()
            .key(format!("pin-zone-{}", z.zone))
            .absolute((z.x - 11.0).max(8.0), (z.y - 11.0).max(8.0))
            .size(22.0, 22.0)
            .center()
            .fill(pal.panel_bg)
            .border(1.0, pal.accent)
            .child(
                text(format!("{}", z.zone))
                    .font(mono(10.5, 700.0))
                    .color(pal.white_ink),
            );
        layer = layer.child(z_pin);
    }

    for p in &s.projections.players {
        let status = if p.channeling > 0.02 {
            format!("CHANNELING {:.0}%", p.channeling * 100.0)
        } else if p.active {
            "ACTIVE CONDUIT".to_string()
        } else if p.volunteering {
            "VOLUNTEERING".to_string()
        } else if !p.connected {
            "OFFLINE".to_string()
        } else {
            p.avatar_label.to_uppercase()
        };

        let border_col = if p.active || p.channeling > 0.02 || p.volunteering {
            pal.accent
        } else {
            pal.accent_dim
        };

        // Clamp nameplate outside top-left HUD (428x210) and top-right QR dock (w-300..w, 0..380)
        let mut px = (p.x - 64.0).clamp(16.0, (s.viewport_w - 160.0).max(16.0));
        let mut py = (p.y - 42.0).clamp(16.0, (s.viewport_h - 86.0).max(16.0));
        if px < 436.0 && py < 214.0 {
            py = 218.0;
        }
        if !s.qr_collapsed && px + 140.0 > s.viewport_w - 300.0 && py < 390.0 {
            px = (s.viewport_w - 448.0).max(16.0);
        }

        let pin = col()
            .key(format!("pin-pl-{}", p.id))
            .absolute(px, py)
            .px(8.0)
            .py(4.0)
            .fill(rune_srgb_color(0x030805, 0.92))
            .border(1.5, border_col)
            .child(
                text(p.name.to_uppercase())
                    .font(mono(10.5, if p.active { 700.0 } else { 500.0 }))
                    .color(if p.active { pal.white_ink } else { pal.accent }),
            )
            .child(text(status).font(mono(8.5, 500.0)).color(pal.sub_ink));
        layer = layer.child(pin);
    }

    layer
}

fn build_top_left_hud(s: &HostAppState, pal: Palette) -> El {
    let snap = &s.snapshot;
    let is_sub = snap.mode == GameMode::Subdecadence;
    let mode_label = if is_sub {
        "SUBDECADENCE [9]"
    } else {
        "DECADENCE [10]"
    };
    let phase_label = match &snap.phase {
        GamePhase::Lobby => "LOBBY",
        GamePhase::AwaitingChannel => "AWAITING_CHANNEL",
        GamePhase::AwaitingStationChoice { .. } => "CHOOSE_STATION",
        GamePhase::AwaitingPassConduit => "PASS_CONDUIT",
        GamePhase::RoundComplete => "ROUND_COMPLETE",
        GamePhase::AeonConcluded => "AEON_CONCLUDED",
    };

    let active_name = snap
        .active_player_id
        .as_deref()
        .and_then(|id| snap.players.iter().find(|p| p.id == id))
        .map(|p| p.name.to_uppercase())
        .unwrap_or_else(|| "--".to_string());

    let score_str = if snap.current_round_score_preview >= 0 {
        format!("+{}", snap.current_round_score_preview)
    } else {
        format!("{}", snap.current_round_score_preview)
    };

    let guide = contextual_guide(s);

    col()
        .key("hud-top-left")
        .w_full()
        .px(12.0)
        .py(12.0)
        .gap(6.0)
        .fill(pal.panel_bg)
        .border(1.0, pal.accent_dim)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(format!("AOE // AEON_IDX +{:02}", snap.aeon_angelic_index))
                        .font(mono(13.5, 700.0))
                        .color(pal.accent_bright)
                        .grow(1.0),
                )
                .child(crt_btn(
                    "btn-rules",
                    "RULES // ?",
                    pal,
                    false,
                    true,
                    |st: &mut HostAppState, _| {
                        st.show_rules = !st.show_rules;
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    row()
                        .px(6.0)
                        .py(2.0)
                        .fill(pal.accent_bg)
                        .border(1.0, pal.accent)
                        .child(text(mode_label).font(mono(9.5, 700.0)).color(pal.accent)),
                )
                .child(
                    text(format!("PHASE: {phase_label}"))
                        .font(mono(10.0, 500.0))
                        .color(pal.sub_ink),
                ),
        )
        .child(
            row()
                .w_full()
                .child(
                    text(format!(
                        "AEON {} // R{} ({}/10)",
                        snap.aeon_number, snap.round_number, snap.cards_channeled_in_round
                    ))
                    .font(mono(10.5, 500.0))
                    .color(pal.accent)
                    .grow(1.0),
                )
                .child(
                    text(format!("LIVE_SCORE: {score_str}"))
                        .font(mono(10.5, 600.0))
                        .color(pal.white_ink),
                ),
        )
        .child(
            row()
                .w_full()
                .child(
                    text(format!("CONDUIT: {active_name}"))
                        .font(mono(10.5, 500.0))
                        .color(pal.accent)
                        .grow(1.0),
                )
                .child(
                    text(format!("PEERS: {}", s.peer_count))
                        .font(mono(10.5, 500.0))
                        .color(pal.sub_ink),
                ),
        )
        .child(
            row()
                .w_full()
                .px(7.0)
                .py(5.0)
                .fill(pal.accent_bg)
                .border(1.0, pal.accent_dim)
                .child(
                    text(guide)
                        .font(mono(9.5, 500.0))
                        .color(pal.accent_bright)
                        .wrap(),
                ),
        )
}

fn build_bottom_left_oracle(s: &HostAppState, pal: Palette) -> El {
    let enabled = s.oracle.is_enabled();
    let open = s.oracle.is_panel_open();
    let llm_on = s.oracle.is_llm_enabled();
    let badge = s.oracle.state_badge();
    let speaking = s.oracle.is_speaking();
    let level = s.oracle.audio_level();
    let phase = s.oracle.orb_phase();
    let is_sub = s.snapshot.mode == GameMode::Subdecadence;

    let accent_hex = if is_sub { 0xFF2040 } else { 0x00FF66 };
    let bright_hex = if is_sub { 0xFF8095 } else { 0x80FFB3 };

    let mut dock = col()
        .key("hud-oracle-bottom-left")
        .pin(Some(16.0), None, None, Some(42.0))
        .gap(8.0);

    // 1. Collapsible Configuration Panel (opens above the orb; collapsing NEVER stops the oracle)
    if open {
        let bar_max_w = 324.0_f32;
        let mut cfg_panel = col()
            .key("hud-oracle-config")
            .w(350.0)
            .px(12.0)
            .py(10.0)
            .gap(7.0)
            .fill(pal.panel_bg)
            .border(1.0, if enabled { pal.accent } else { pal.accent_dim })
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text("VOICE ORACLE // CONFIG")
                            .font(mono(10.0, 700.0))
                            .color(pal.accent_bright)
                            .grow(1.0),
                    )
                    .child(
                        row()
                            .px(6.0)
                            .py(2.0)
                            .fill(if enabled { pal.accent_bg_hover } else { pal.accent_bg })
                            .border(1.0, if enabled { pal.accent } else { pal.accent_dim })
                            .child(
                                text(badge)
                                    .font(mono(8.5, 700.0))
                                    .color(if enabled { pal.white_ink } else { pal.sub_ink }),
                            ),
                    )
                    .child(crt_btn(
                        "btn-oracle-collapse",
                        "–",
                        pal,
                        false,
                        true,
                        |st: &mut HostAppState, _| {
                            st.oracle.toggle_panel();
                        },
                    )),
            )
            // Engine mode toggle: LIGHT (Kokoro-Q8 WASM + CCRU archive) vs + LOCAL LLM
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        crt_btn(
                            "btn-oracle-mode-light",
                            "LIGHT [ARCHIVE]",
                            pal,
                            !llm_on,
                            true,
                            |st: &mut HostAppState, _| {
                                if st.oracle.is_llm_enabled() {
                                    st.oracle.toggle_llm();
                                }
                            },
                        )
                        .grow(1.0),
                    )
                    .child(
                        crt_btn(
                            "btn-oracle-mode-llm",
                            "+ LOCAL LLM",
                            pal,
                            llm_on,
                            true,
                            |st: &mut HostAppState, _| {
                                if !st.oracle.is_llm_enabled() {
                                    st.oracle.toggle_llm();
                                }
                            },
                        )
                        .grow(1.0),
                    ),
            )
            .child(
                text(if llm_on {
                    "Kokoro-Q8 WASM voice + Gemma3-270M local LLM (~340 MB). Toggle LIGHT to unload LLM."
                } else {
                    "LIGHT MODE: Kokoro-Q8 WASM voice (~90 MB, zero GPU lag) + instant CCRU archive scripts."
                })
                .font(mono(8.5, 400.0))
                .color(pal.sub_ink)
                .wrap(),
            );

        if enabled {
            let tts_pct = s.oracle.tts_pct();
            let tts_fill =
                (bar_max_w * (tts_pct as f32 / 100.0)).max(if tts_pct > 0 { 4.0 } else { 0.0 });
            cfg_panel = cfg_panel.child(oracle_progress_row(
                "TTS",
                s.oracle.tts_label(),
                tts_pct,
                tts_fill,
                bar_max_w,
                pal,
            ));

            if llm_on {
                let llm_pct = s.oracle.llm_pct();
                let llm_fill = (bar_max_w * (llm_pct as f32 / 100.0))
                    .max(if llm_pct > 0 { 4.0 } else { 0.0 });
                cfg_panel = cfg_panel.child(oracle_progress_row(
                    "LLM",
                    s.oracle.llm_label(),
                    llm_pct,
                    llm_fill,
                    bar_max_w,
                    pal,
                ));
            }
        }

        cfg_panel = cfg_panel.child(
            crt_btn(
                if enabled {
                    "btn-banish-oracle"
                } else {
                    "btn-summon-oracle"
                },
                if enabled {
                    "BANISH ORACLE [V]"
                } else {
                    "SUMMON THE ORACLE [V]"
                },
                pal,
                !enabled,
                true,
                |st: &mut HostAppState, _| {
                    st.oracle.toggle();
                },
            )
            .w_full(),
        );

        dock = dock.child(cfg_panel);
    }

    // 2. Always-visible Speaking Orb + Compact Control Pill
    let breath = (phase.sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    let energy = if !enabled {
        0.0
    } else if speaking {
        (0.28 + level * 0.72).clamp(0.0, 1.0)
    } else if badge == "SUMMONING" {
        0.18 + breath * 0.35
    } else {
        0.08 + breath * 0.14
    };

    let orb_box = 58.0_f32;
    let halo_d = (36.0 + energy * 22.0).clamp(36.0, 58.0);
    let mid_d = (30.0 + (energy * 14.0) + (phase * 1.7).cos().abs() * if speaking { 5.0 } else { 1.5 })
        .clamp(30.0, 48.0);
    let core_d = (24.0 + energy * 6.0).clamp(24.0, 32.0);

    let halo_alpha = if enabled { 0.10 + energy * 0.32 } else { 0.04 };
    let mid_alpha = if enabled { 0.22 + energy * 0.45 } else { 0.12 };
    let core_alpha = if enabled { 0.35 + energy * 0.55 } else { 0.10 };

    // 5-bar micro voice spectrum inside the orb core
    let mut bars = row().gap(2.0).center();
    for i in 0..5 {
        let fi = i as f32;
        let center_bias = 1.0 - (fi - 2.0).abs() * 0.22;
        let wave = (phase * (1.3 + fi * 0.42) + fi * 1.15).sin() * 0.5 + 0.5;
        let h = if !enabled {
            3.0
        } else if speaking {
            (4.0 + (level * 14.0 * center_bias) * (0.45 + wave * 0.55)).clamp(3.0, 18.0)
        } else if badge == "SUMMONING" {
            (4.0 + wave * 8.0 * center_bias).clamp(3.0, 12.0)
        } else {
            (3.0 + wave * 3.0 * center_bias).clamp(3.0, 6.0)
        };
        bars = bars.child(
            el().w(2.5)
                .h(h)
                .radius(2.0)
                .fill(rune_srgb_color(
                    if speaking { bright_hex } else { accent_hex },
                    if enabled { 0.92 } else { 0.35 },
                )),
        );
    }

    let orb_widget = el()
        .key("oracle-speaking-orb")
        .w(orb_box)
        .h(orb_box)
        .cursor(Cursor::Pointer)
        .on_press(|st: &mut HostAppState| {
            st.oracle.toggle_panel();
        })
        // Outer acoustic halo
        .child(
            el().pin(
                Some((orb_box - halo_d) * 0.5),
                Some((orb_box - halo_d) * 0.5),
                None,
                None,
            )
            .w(halo_d)
            .h(halo_d)
            .radius(999.0)
            .fill(rune_srgb_color(accent_hex, halo_alpha))
            .border(1.0, rune_srgb_color(accent_hex, if enabled { 0.35 + energy * 0.55 } else { 0.18 })),
        )
        // Mid resonant ring
        .child(
            el().pin(
                Some((orb_box - mid_d) * 0.5),
                Some((orb_box - mid_d) * 0.5),
                None,
                None,
            )
            .w(mid_d)
            .h(mid_d)
            .radius(999.0)
            .fill(rune_srgb_color(accent_hex, mid_alpha * 0.45))
            .border(1.5, rune_srgb_color(bright_hex, mid_alpha)),
        )
        // Luminous core + 5-bar audio spectrum
        .child(
            row()
                .pin(
                    Some((orb_box - core_d) * 0.5),
                    Some((orb_box - core_d) * 0.5),
                    None,
                    None,
                )
                .w(core_d)
                .h(core_d)
                .radius(999.0)
                .center()
                .fill(rune_srgb_color(if is_sub { 0x160307 } else { 0x04140A }, 0.94))
                .border(1.5, rune_srgb_color(bright_hex, core_alpha))
                .child(bars),
        );

    let orb_status_text = if !enabled {
        "DORMANT".to_string()
    } else if speaking {
        "SPEAKING".to_string()
    } else if badge == "SUMMONING" {
        format!("BOOT {:02}%", s.oracle.tts_pct())
    } else if llm_on {
        "LIVE // LLM".to_string()
    } else {
        "ONLINE // LIGHT".to_string()
    };

    let mut pill = row()
        .key("oracle-orb-pill")
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .center_y()
        .radius(999.0)
        .fill(rune_srgb_color(if is_sub { 0x0F0306 } else { 0x030B06 }, 0.90))
        .border(
            1.5,
            if speaking {
                pal.accent_bright
            } else if enabled {
                pal.accent
            } else {
                pal.accent_dim
            },
        )
        .child(orb_widget)
        .child(
            col()
                .gap(2.0)
                .child(
                    text("ORACLE")
                        .font(mono(9.5, 700.0))
                        .color(pal.accent_bright),
                )
                .child(
                    text(orb_status_text)
                        .font(mono(8.5, 600.0))
                        .color(if speaking {
                            pal.white_ink
                        } else if enabled {
                            pal.accent
                        } else {
                            pal.sub_ink
                        }),
                ),
        );

    if !enabled {
        pill = pill.child(crt_btn(
            "btn-orb-summon",
            "SUMMON",
            pal,
            true,
            true,
            |st: &mut HostAppState, _| {
                st.oracle.toggle();
            },
        ));
    }

    pill = pill.child(crt_btn(
        "btn-orb-cfg",
        if open { "CFG ▾" } else { "CFG ▴" },
        pal,
        open,
        true,
        |st: &mut HostAppState, _| {
            st.oracle.toggle_panel();
        },
    ));

    dock.child(pill)
}

fn oracle_progress_row(
    tag: &str,
    label: &str,
    pct: u8,
    fill_w: f32,
    max_w: f32,
    pal: Palette,
) -> El {
    let pct_str = if pct >= 100 {
        "READY".to_string()
    } else {
        format!("{pct:02}%")
    };
    col()
        .w_full()
        .gap(3.0)
        .child(
            row()
                .w_full()
                .child(
                    text(format!("{tag} // {label}"))
                        .font(mono(9.0, 500.0))
                        .color(pal.accent)
                        .grow(1.0),
                )
                .child(
                    text(pct_str)
                        .font(mono(9.0, 700.0))
                        .color(if pct >= 100 { pal.white_ink } else { pal.sub_ink }),
                ),
        )
        .child(
            el().w(max_w)
                .h(6.0)
                .fill(pal.accent_bg)
                .border(1.0, pal.accent_dim)
                .child(el().w(fill_w).h(4.0).fill(pal.accent)),
        )
}

fn contextual_guide(s: &HostAppState) -> String {
    let snap = &s.snapshot;
    let connected = snap.players.iter().filter(|p| p.connected).count();
    let active = snap
        .active_player_id
        .as_deref()
        .and_then(|id| snap.players.iter().find(|p| p.id == id))
        .map(|p| p.name.to_uppercase())
        .unwrap_or_else(|| "CONDUIT".to_string());

    match &snap.phase {
        GamePhase::Lobby => {
            if connected == 0 {
                "> SCAN QR OR CLICK [OPEN PHONE SIM] TO LINK ADEPTS".to_string()
            } else {
                format!("> {connected} ADEPT(S) LINKED :: PRESS [INITIATE AEON] TO BEGIN")
            }
        }
        GamePhase::AwaitingChannel => {
            if snap.cards_channeled_in_round < 5 {
                let st_num = snap.cards_channeled_in_round + 1;
                format!("> SET-1 ({st_num}/5): {active} SWIPES UP TO ANCHOR STATION 0{st_num}")
            } else {
                let s2 = snap.cards_channeled_in_round - 4;
                let target = snap.mode.pair_target();
                format!("> SET-2 ({s2}/5): {active} SWIPES UP TO PAIR (SUM = {target})")
            }
        }
        GamePhase::AwaitingStationChoice { .. } => {
            format!("> AMBIGUOUS MATCH: {active} CHOOSES TARGET PYLON ON PHONE")
        }
        GamePhase::AwaitingPassConduit => {
            format!("> {active} PASSES CONDUIT :: OTHERS HOLD DECK TO VOLUNTEER")
        }
        GamePhase::RoundComplete => {
            "> POSITIVE ROUND SURVIVED :: ADVANCE TO NEXT ROUND".to_string()
        }
        GamePhase::AeonConcluded => {
            "> AEON SEALED :: PANDEMONIUM MATRIX DEMON INVOKED".to_string()
        }
    }
}

fn build_top_right_dock(s: &HostAppState, pal: Palette) -> El {
    let snap = &s.snapshot;
    let connected_count = snap.players.iter().filter(|p| p.connected).count();
    let is_sub = snap.mode == GameMode::Subdecadence;

    if s.qr_collapsed {
        return row()
            .key("hud-dock-collapsed")
            .pin(None, Some(16.0), Some(16.0), None)
            .gap(8.0)
            .child(crt_btn(
                "btn-show-qr",
                &format!("SHOW QR // {connected_count} ADEPTS [Q]"),
                pal,
                false,
                true,
                |st: &mut HostAppState, _| {
                    st.qr_collapsed = false;
                },
            ));
    }

    let in_lobby = matches!(snap.phase, GamePhase::Lobby);
    let in_round_complete = matches!(snap.phase, GamePhase::RoundComplete);
    let can_switch_mode = matches!(snap.phase, GamePhase::Lobby | GamePhase::AeonConcluded);
    let has_ticket = !s.join_url.is_empty();

    let qr_box = if let Some(qr_px) = &s.qr_pixels {
        row()
            .key("qr-frame")
            .w_full()
            .h(176.0)
            .center()
            .fill(rune_srgb_color(0x020503, 1.0))
            .border(1.0, pal.accent)
            .child(
                el().key("qr-img")
                    .size(164.0, 164.0)
                    .pixels(qr_px)
                    .image_filter(ImageFilter::Nearest),
            )
    } else {
        row()
            .key("qr-frame-loading")
            .w_full()
            .h(176.0)
            .center()
            .px(10.0)
            .py(10.0)
            .fill(rune_srgb_color(0x020503, 1.0))
            .border(1.0, pal.accent_dim)
            .child(
                text(s.net_status.clone())
                    .font(mono(10.0, 500.0))
                    .color(pal.sub_ink)
                    .wrap(),
            )
    };

    let mut adept_col = col().key("adept-list").w_full().gap(4.0);
    if snap.players.is_empty() {
        adept_col = adept_col.child(
            row()
                .w_full()
                .px(6.0)
                .py(4.0)
                .border(1.0, pal.accent_dim)
                .child(
                    text("AWAITING PHONE UPLINK...")
                        .font(mono(9.5, 400.0))
                        .color(pal.sub_ink),
                ),
        );
    } else {
        for p in &snap.players {
            let is_act = snap.active_player_id.as_deref() == Some(p.id.as_str());
            let tag = if !p.connected {
                "OFFLINE"
            } else if is_act {
                "CONDUIT"
            } else if p.volunteering {
                "VOLUNTEER"
            } else {
                "LINKED"
            };
            adept_col = adept_col.child(
                row()
                    .key(format!("adept-{}", p.id))
                    .w_full()
                    .px(6.0)
                    .py(3.5)
                    .fill(if is_act { pal.accent_bg } else { rune_srgb_color(0x000000, 0.35) })
                    .border(1.0, if is_act { pal.accent } else { pal.accent_dim })
                    .child(
                        text(p.name.to_uppercase())
                            .font(mono(10.0, if is_act { 700.0 } else { 500.0 }))
                            .color(if is_act { pal.white_ink } else { pal.accent })
                            .grow(1.0),
                    )
                    .child(text(tag).font(mono(9.5, 600.0)).color(pal.sub_ink)),
            );
        }
    }

    let copy_label = if s.copied_flash > 0.0 {
        "COPIED!"
    } else {
        "COPY JOIN URL"
    };

    let mut dock = col()
        .key("hud-dock")
        .pin(None, Some(16.0), Some(16.0), None)
        .w(276.0)
        .px(12.0)
        .py(12.0)
        .gap(8.0)
        .fill(pal.panel_bg)
        .border(1.0, pal.accent_dim)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(format!("UPLINK // {connected_count} ADEPTS"))
                        .font(mono(10.5, 700.0))
                        .color(pal.accent)
                        .grow(1.0),
                )
                .child(crt_btn(
                    "btn-hide-qr",
                    "HIDE [Q]",
                    pal,
                    false,
                    true,
                    |st: &mut HostAppState, _| {
                        st.qr_collapsed = true;
                    },
                )),
        )
        .child(qr_box)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    crt_btn(
                        "btn-copy",
                        copy_label,
                        pal,
                        false,
                        has_ticket,
                        |st: &mut HostAppState, tx: &mut Tx| {
                            if !st.join_url.is_empty() {
                                tx.copy(st.join_url.clone());
                                st.copied_flash = 1.5;
                            }
                        },
                    )
                    .grow(1.0),
                )
                .child(
                    crt_btn(
                        "btn-sim",
                        "OPEN PHONE SIM",
                        pal,
                        false,
                        has_ticket,
                        |st: &mut HostAppState, tx: &mut Tx| {
                            if !st.join_url.is_empty() {
                                let _ = tx.open_url(&st.join_url);
                            }
                        },
                    )
                    .grow(1.0),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    crt_btn(
                        "btn-mode-dec",
                        "DECADENCE [10]",
                        pal,
                        !is_sub,
                        can_switch_mode,
                        |st: &mut HostAppState, _| {
                            st.set_mode(false);
                        },
                    )
                    .grow(1.0),
                )
                .child(
                    crt_btn(
                        "btn-mode-sub",
                        "SUBDEC [9]",
                        pal,
                        is_sub,
                        can_switch_mode,
                        |st: &mut HostAppState, _| {
                            st.set_mode(true);
                        },
                    )
                    .grow(1.0),
                ),
        )
        .child(adept_col);

    if in_lobby {
        dock = dock.child(crt_btn(
            "btn-initiate",
            "INITIATE AEON",
            pal,
            false,
            connected_count > 0,
            |st: &mut HostAppState, _| {
                st.start_aeon();
            },
        ));
    } else if in_round_complete {
        dock = dock.child(crt_btn(
            "btn-next-round",
            "NEXT ROUND",
            pal,
            true,
            true,
            |st: &mut HostAppState, _| {
                st.start_next_round();
            },
        ));
    }

    if !in_lobby {
        dock = dock.child(crt_btn(
            "btn-lobby",
            "RETURN TO LOBBY",
            pal,
            false,
            true,
            |st: &mut HostAppState, _| {
                st.return_to_lobby();
            },
        ));
    }

    dock
}

fn build_oracle_subtitle(subtitle: &str, oracle_panel_open: bool, pal: Palette) -> El {
    let left_pad = if oracle_panel_open { 384.0 } else { 286.0 };
    row()
        .key("oracle-subtitle-wrap")
        .pin(Some(left_pad), None, Some(120.0), Some(42.0))
        .center()
        .inert()
        .child(
            row()
                .key("oracle-subtitle-pill")
                .w_full()
                .px(14.0)
                .py(8.0)
                .gap(10.0)
                .center_y()
                .fill(rune_srgb_color(0x030805, 0.92))
                .border(1.5, pal.accent)
                .child(
                    text("ORACLE //")
                        .font(mono(10.5, 700.0))
                        .color(pal.accent_bright),
                )
                .child(
                    text(subtitle)
                        .font(mono(11.0, 500.0))
                        .color(pal.white_ink)
                        .wrap()
                        .grow(1.0),
                ),
        )
}

fn build_bottom_ticker(s: &HostAppState, pal: Palette) -> El {
    let feed = if s.ticker_history.is_empty() {
        "CCRU // DECADENCE_RUNE CONSOLE ONLINE".to_string()
    } else {
        s.ticker_history.join("   ///   ")
    };

    row()
        .key("hud-ticker")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(30.0)
        .px(14.0)
        .gap(12.0)
        .center_y()
        .fill(pal.panel_bg)
        .border(1.0, pal.accent_dim)
        .child(
            text("CCRU // TELEMETRY")
                .font(mono(10.5, 700.0))
                .color(pal.accent_bright),
        )
        .child(
            text(feed)
                .font(mono(10.5, 400.0))
                .color(pal.accent)
                .truncate()
                .grow(1.0),
        )
}

fn build_outcome_modal(s: &HostAppState, pal: Palette) -> Option<El> {
    let snap = &s.snapshot;
    match &snap.phase {
        GamePhase::AeonConcluded => {
            let rec = snap.oracle_record.as_ref()?;
            let d = &rec.invoked_demon;
            let kicker = if rec.termination_without_loss {
                "PANDEMONIUM MATRIX // TERMINATION WITHOUT LOSS"
            } else {
                "PANDEMONIUM MATRIX // DEMON INVOKED"
            };

            let mut domains = col().w_full().gap(3.0);
            if let Some(last) = rec.round_history.last() {
                for st in &last.stations {
                    let s1 = st
                        .set1_card
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "--".to_string());
                    let s2 = match (st.paired_set2_card, st.pair_score) {
                        (Some(c2), Some(sc)) => format!("PAIRED {c2} (+{sc})"),
                        _ => "UNPAIRED".to_string(),
                    };
                    domains = domains.child(
                        text(format!(
                            "ST_0{} {} :: {} // {}",
                            st.station.number(),
                            st.station.info().domain_lord.to_uppercase(),
                            s1,
                            s2
                        ))
                        .font(mono(10.5, 400.0))
                        .color(pal.sub_ink),
                    );
                }
            }

            let mut card = col()
                .key("modal-card")
                .w(560.0)
                .px(22.0)
                .py(22.0)
                .gap(12.0)
                .fill(pal.panel_bg)
                .border(2.0, pal.accent)
                .child(text(kicker).font(mono(10.5, 600.0)).color(pal.sub_ink))
                .child(
                    text(format!(
                        "{} // {}",
                        d.mesh_code.to_uppercase(),
                        d.name.to_uppercase()
                    ))
                    .font(mono(22.0, 700.0))
                    .color(pal.white_ink),
                )
                .child(
                    row()
                        .w_full()
                        .gap(16.0)
                        .child(
                            text(format!("NET-SPAN: {}", d.net_span_label))
                                .font(mono(11.5, 600.0))
                                .color(pal.accent)
                                .grow(1.0),
                        )
                        .child(
                            text(format!("CLASS: {}", d.class_label.to_uppercase()))
                                .font(mono(11.5, 600.0))
                                .color(pal.accent)
                                .grow(1.0),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(16.0)
                        .child(
                            text(format!("AEON_IDX: +{}", rec.final_angelic_index))
                                .font(mono(11.5, 600.0))
                                .color(pal.accent_bright)
                                .grow(1.0),
                        )
                        .child(
                            text(format!("TERM_SCORE: {}", rec.terminating_round_score))
                                .font(mono(11.5, 600.0))
                                .color(pal.accent_bright)
                                .grow(1.0),
                        ),
                )
                .child(
                    text(format!("DOMAIN: {}", d.title.to_uppercase()))
                        .font(mono(11.5, 600.0))
                        .color(pal.white_ink)
                        .wrap(),
                )
                .child(domains);

            if let Some(verdict) = s.oracle.latest_verdict() {
                card = card.child(build_modal_verdict_box(verdict, pal));
            }

            card = card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        crt_btn(
                            "btn-modal-new-aeon",
                            "NEW AEON",
                            pal,
                            true,
                            true,
                            |st: &mut HostAppState, _| {
                                st.start_aeon();
                            },
                        )
                        .grow(1.0),
                    )
                    .child(
                        crt_btn(
                            "btn-modal-lobby",
                            "RETURN TO LOBBY",
                            pal,
                            false,
                            true,
                            |st: &mut HostAppState, _| {
                                st.return_to_lobby();
                            },
                        )
                        .grow(1.0),
                    ),
            );

            Some(
                el().key("modal-scrim")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(rune_srgb_color(0x020503, 0.72))
                    .center()
                    .child(card),
            )
        }
        GamePhase::RoundComplete => {
            let sum = snap.last_round_summary.as_ref()?;
            let mut card = col()
                .key("modal-round-card")
                .w(520.0)
                .px(22.0)
                .py(22.0)
                .gap(12.0)
                .fill(pal.panel_bg)
                .border(2.0, pal.accent)
                .child(
                    text(format!(
                        "AEON_{:02} // ROUND_{:02} SURVIVED",
                        snap.aeon_number, sum.round_number
                    ))
                    .font(mono(10.5, 600.0))
                    .color(pal.sub_ink),
                )
                .child(
                    text(format!(
                        "ROUND +{} // AOE_IDX +{}",
                        sum.round_score, snap.aeon_angelic_index
                    ))
                    .font(mono(20.0, 700.0))
                    .color(pal.white_ink),
                )
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(
                            text(format!("PAIRS: +{}", sum.pairs_score))
                                .font(mono(11.5, 600.0))
                                .color(pal.accent)
                                .grow(1.0),
                        )
                        .child(
                            text(format!("PENALTY: {}", sum.unpaired_penalty))
                                .font(mono(11.5, 600.0))
                                .color(pal.accent)
                                .grow(1.0),
                        ),
                )
                .child(
                    text(format!(
                        "ANGELIC READOUT: {} // {}",
                        snap.angelic_readout.order.to_uppercase(),
                        snap.angelic_readout.gloss.to_uppercase()
                    ))
                    .font(mono(11.0, 500.0))
                    .color(pal.accent_bright)
                    .wrap(),
                );

            if let Some(verdict) = s.oracle.latest_verdict() {
                card = card.child(build_modal_verdict_box(verdict, pal));
            }

            card = card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        crt_btn(
                            "btn-modal-next",
                            "NEXT ROUND",
                            pal,
                            true,
                            true,
                            |st: &mut HostAppState, _| {
                                st.start_next_round();
                            },
                        )
                        .grow(1.0),
                    )
                    .child(
                        crt_btn(
                            "btn-modal-round-lobby",
                            "LOBBY",
                            pal,
                            false,
                            true,
                            |st: &mut HostAppState, _| {
                                st.return_to_lobby();
                            },
                        )
                        .grow(1.0),
                    ),
            );

            Some(
                el().key("modal-round-scrim")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(rune_srgb_color(0x020503, 0.68))
                    .center()
                    .child(card),
            )
        }
        _ => None,
    }
}

fn build_modal_verdict_box(verdict: &str, pal: Palette) -> El {
    col()
        .key("modal-oracle-verdict")
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(4.0)
        .fill(pal.accent_bg)
        .border(1.0, pal.accent)
        .child(
            text("ORACLE VERDICT //")
                .font(mono(9.5, 700.0))
                .color(pal.accent_bright),
        )
        .child(
            text(verdict)
                .font(mono(11.0, 500.0))
                .color(pal.white_ink)
                .wrap(),
        )
}

fn build_rules_modal(pal: Palette) -> El {
    let section = |title: &str, body: &str| {
        col()
            .w_full()
            .gap(4.0)
            .child(text(title).font(mono(11.5, 700.0)).color(pal.white_ink))
            .child(text(body).font(mono(10.5, 400.0)).color(pal.accent).wrap())
    };

    el().key("rules-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rune_srgb_color(0x020503, 0.78))
        .center()
        .child(
            col()
                .key("rules-card")
                .w(580.0)
                .h(560.0)
                .px(20.0)
                .py(20.0)
                .gap(12.0)
                .fill(pal.panel_bg)
                .border(2.0, pal.accent)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text("AOE FIELD MANUAL // DECADENCE RUNE")
                                .font(mono(15.0, 700.0))
                                .color(pal.white_ink)
                                .grow(1.0),
                        )
                        .child(crt_btn(
                            "btn-close-rules",
                            "CLOSE [ESC]",
                            pal,
                            false,
                            true,
                            |st: &mut HostAppState, _| {
                                st.show_rules = false;
                            },
                        )),
                )
                .child(
                    col()
                        .key("rules-scroll")
                        .w_full()
                        .grow(1.0)
                        .gap(12.0)
                        .scroll(ScrollSpec::default())
                        .child(section(
                            "01 // THE 3-STEP RITUAL",
                            "1. SET-1 (CARDS 1-5): Active Adept swipes up on their phone to anchor 5 cards onto the Atlantean Cross Stations (01 Nunnil Ixor -> 05 Metaka Metaka).\n2. SET-2 (CARDS 6-10): Next 5 cards attempt to PAIR with any unpaired Set-1 card summing to 10 (Decadence) or 9 (Subdecadence).\n3. PASS THE CONDUIT: In multiplayer, pass the conduit after each card. Others hold their deck to pulse VOLUNTEER.",
                        ))
                        .child(section(
                            "02 // SCORING CHEAT SHEET (DECADENCE = SUM 10)",
                            "• PAIRED CARDS: Score +|A - B| -> 9+1 = +8, 8+2 = +6, 7+3 = +4, 6+4 = +2, 5+5 = +0.\n• UNPAIRED SET-1 CARD: Penalizes -VALUE (e.g., unpaired 8 = -8).\n• UNMATCHED SET-2 CARD: 0 penalty (parked on console rim).\n• ROUND > 0: Adds to AEON_IDX; survive into Next Round!\n• ROUND <= 0: Seals the Aeon & invokes Pandemonium Matrix Demon at Mesh = |score| (Score 0 = Mesh-00 Lurgo: Termination Without Loss).",
                        ))
                        .child(section(
                            "03 // WORKED EXAMPLE",
                            "Set-1: [9, 7, 5, 4, 2]. Set-2 pairs 9+1 (+8), 7+3 (+4), 4+6 (+2) = +14 pairs.\nUnpaired Set-1: 5 (-5) and 2 (-2) = -7 penalty.\nNet Round Score = +14 - 7 = +7 => AEON_IDX +7 -> NEXT ROUND!",
                        ))
                        .child(section(
                            "04 // SUBDECADENCE (40-CARD DECK, QUEENS = 0, SUM = 9)",
                            "Shifts console to Infrared Crimson & projects the CCRU Numogram. 9-sum pairs invoke the 5 Syzygies:\n• 9::0 UTTUNUL (Plex -> Z9, +9)  • 8::1 MURRUMUR (Surge -> Z7, +7)\n• 7::2 ODDUBB (Hold -> Z5, +5)   • 6::3 DJYNXX (Warp -> Z3, +3)\n• 5::4 KATAK (Sink -> Z1, +1)",
                        ))
                        .child(section(
                            "05 // CONSOLE CONTROLS",
                            "• DRAG 3D TABLE: Orbit camera   • SCROLL WHEEL: Zoom camera\n• [Q] KEY: Toggle QR Uplink dock   • [V] KEY: Toggle Local Voice Oracle\n• [?] KEY: Toggle Field Manual   • [ESC]: Close modal",
                        )),
                ),
        )
}

fn crt_btn(
    key: &str,
    label: &str,
    pal: Palette,
    active: bool,
    enabled: bool,
    on_press: impl Fn(&mut HostAppState, &mut Tx) + 'static,
) -> El {
    let mut btn = row()
        .key(key)
        .px(9.0)
        .py(6.5)
        .center()
        .fill(if active { pal.accent } else { pal.accent_bg })
        .border(1.0, if enabled { pal.accent } else { pal.accent_dim })
        .child(
            text(label)
                .font(mono(10.0, 700.0))
                .color(if active {
                    pal.dark_ink
                } else if enabled {
                    pal.accent
                } else {
                    pal.accent_dim
                }),
        );

    if enabled {
        btn = btn
            .hover_fill(if active { pal.accent_bright } else { pal.accent_bg_hover })
            .cursor(Cursor::Pointer)
            .on_press(on_press);
    }

    btn
}
