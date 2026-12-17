use std::cell::OnceCell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use decadence_core::deck::{Card, GameMode};
use decadence_core::lore::StationId;
use decadence_core::protocol::{GameEvent, GameSnapshot};
use relic::prelude::*;

use crate::avatars::add_avatar_to_scene;
use crate::card_tex::{build_card_back_texture, build_card_texture};

/// Exact canonical 3D world positions of the 5 Atlantean Cross Stations.
/// Note: Center (0, 0, 0) is strictly OPEN (no pylon!).
pub fn station_world_pos(station: StationId) -> Vec3 {
    match station {
        StationId::MemoriesAndDreams => Vec3::new(0.0, 0.0, 1.8), // Station 1: Upper-South (+9)
        StationId::CreativePower => Vec3::new(2.4, 0.0, 0.0),     // Station 2: East (+8)
        StationId::DestructivePower => Vec3::new(-2.4, 0.0, 0.0), // Station 3: West (+7)
        StationId::FarFuture => Vec3::new(0.0, 0.0, -2.2),        // Station 4: North (+6)
        StationId::DeepPast => Vec3::new(0.0, 0.0, 3.6),          // Station 5: Deep-South (+5)
    }
}

/// Position an avatar around the outer rim of the circular console table in curated
/// non-occluded slots (clear of top-left HUD, top-right QR dock, and bottom ticker).
pub fn avatar_rim_pos(index: usize, _total: usize) -> (Vec3, f32) {
    // Angles in degrees around table center (0, 0, 0.45):
    // 0 = +X (right), +90 = +Z (front/bottom), 180 = -X (left), -90 = -Z (back/top)
    const SLOTS_DEG: [f32; 6] = [
        152.0,  // Slot 0: Left-lower-mid (cleanly below top-left HUD!)
        24.0,   // Slot 1: Right-lower-mid (cleanly below top-right QR dock!)
        -112.0, // Slot 2: Upper-center-left (right of top-left HUD)
        -64.0,  // Slot 3: Upper-center-right (left of top-right QR dock)
        122.0,  // Slot 4: Lower-left rim
        54.0,   // Slot 5: Lower-right rim
    ];
    let deg = SLOTS_DEG[index % SLOTS_DEG.len()];
    let angle = deg.to_radians();
    let radius = 5.45;
    let x = angle.cos() * radius;
    let z = 0.45 + angle.sin() * radius;
    let look_yaw = (-x).atan2(-(z - 0.45));
    (Vec3::new(x, 1.45, z), look_yaw)
}

/// Active parabolic flying-card animation when a card commits from an avatar to a station.
#[derive(Clone, Debug)]
struct FlyingCard {
    card: Card,
    from: Vec3,
    to: Vec3,
    elapsed: f32,
    duration: f32,
    is_pair: bool,
}

#[derive(Clone, Debug)]
pub struct ProjectedStation {
    pub number: u8,
    pub charge: i8,
    pub name: String,
    pub domain_lord: String,
    pub x: f32,
    pub y: f32,
    pub set1: Option<String>,
    pub set2: Option<String>,
    pub pair_score: Option<i32>,
    pub syzygy_name: Option<String>,
    pub arc_x: Option<f32>,
    pub arc_y: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct ProjectedPlayer {
    pub id: String,
    pub name: String,
    pub avatar_label: String,
    pub x: f32,
    pub y: f32,
    pub active: bool,
    pub connected: bool,
    pub volunteering: bool,
    pub channeling: f32,
}

#[derive(Clone, Debug)]
pub struct ProjectedZone {
    pub zone: u8,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Default)]
pub struct HudProjections {
    pub stations: Vec<ProjectedStation>,
    pub players: Vec<ProjectedPlayer>,
    pub numogram_zones: Vec<ProjectedZone>,
}

/// Stateful 3D Relic scene controller for the Decadence Host Console.
pub struct HostScene {
    time: f32,
    /// Smooth 0.0 (Decadence Matrix Green) -> 1.0 (Subdecadence Infrared Crimson) blend.
    subdecadence_t: f32,
    /// Camera orbit spherical controls.
    cam_yaw: f32,
    cam_pitch: f32,
    cam_dist: f32,
    /// Cached procedural card textures (preserving Texture2D content_id for GPU caching).
    card_textures: HashMap<(Card, bool), Texture2D>,
    /// Lazily built card-back textures (deferred off Frame-1 startup until channeling occurs).
    card_back_decadence: OnceCell<Texture2D>,
    card_back_subdecadence: OnceCell<Texture2D>,
    /// Active flying cards.
    flying_cards: Vec<FlyingCard>,
    /// Ambient particle seeds.
    particle_seeds: Vec<[f32; 4]>,
    /// Cached static geometries & line segments (avoid per-frame CPU tessellation).
    geom_table_slab: Geometry,
    geom_table_rim: Geometry,
    geom_table_glow: Geometry,
    polar_grid_segs: Vec<[Vec3; 2]>,
    polar_tick_segs: Vec<[Vec3; 2]>,
    cross_arms: [(Geometry, Vec3); 4],
    cross_tbars: [(Geometry, Vec3, [Vec3; 2]); 4],
    cross_rails: Vec<[Vec3; 2]>,
}

impl HostScene {
    pub fn new() -> Self {
        let mut particle_seeds = Vec::with_capacity(96);
        let mut s: u64 = 0xD3CA_D30C_E999_0001;
        let mut next_f = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 33) as f32) / (u32::MAX as f32 * 0.5)
        };
        for _ in 0..96 {
            let angle = next_f() * TAU;
            let radius = 3.2 + next_f() * 4.5;
            let phase = next_f() * 6.0;
            let speed = 0.35 + next_f() * 0.55;
            particle_seeds.push([angle, radius, phase, speed]);
        }

        // Precompute static table polar grid once
        let center = Vec3::new(0.0, 0.012, 0.45);
        let mut polar_grid_segs = Vec::with_capacity(5 * 48 + 36);
        for &r in &[1.15_f32, 2.25, 3.35, 4.45, 5.15] {
            let steps = 48;
            for i in 0..steps {
                let a0 = (i as f32 / steps as f32) * TAU;
                let a1 = ((i + 1) as f32 / steps as f32) * TAU;
                polar_grid_segs.push([
                    center + Vec3::new(a0.cos() * r, 0.0, a0.sin() * r),
                    center + Vec3::new(a1.cos() * r, 0.0, a1.sin() * r),
                ]);
            }
        }
        for i in 0..36 {
            let a = (i as f32 / 36.0) * TAU;
            let inner = if i % 3 == 0 { 1.15 } else { 3.35 };
            polar_grid_segs.push([
                center + Vec3::new(a.cos() * inner, 0.0, a.sin() * inner),
                center + Vec3::new(a.cos() * 5.15, 0.0, a.sin() * 5.15),
            ]);
        }

        let tick_center = Vec3::new(0.0, 0.014, 0.45);
        let mut polar_tick_segs = Vec::with_capacity(72);
        for i in 0..72 {
            let a = (i as f32 / 72.0) * TAU;
            let inner = if i % 6 == 0 {
                4.55
            } else if i % 2 == 0 {
                4.82
            } else {
                4.96
            };
            polar_tick_segs.push([
                tick_center + Vec3::new(a.cos() * inner, 0.0, a.sin() * inner),
                tick_center + Vec3::new(a.cos() * 5.14, 0.0, a.sin() * 5.14),
            ]);
        }

        let cross_arms: [(Geometry, Vec3); 4] = [
            (Geometry::from(BoxGeometry::new(0.62, 0.04, 2.30)), Vec3::new(0.0, 0.025, -1.70)),
            (Geometry::from(BoxGeometry::new(0.62, 0.04, 3.60)), Vec3::new(0.0, 0.025, 2.35)),
            (Geometry::from(BoxGeometry::new(2.50, 0.04, 0.62)), Vec3::new(-1.80, 0.025, 0.0)),
            (Geometry::from(BoxGeometry::new(2.50, 0.04, 0.62)), Vec3::new(1.80, 0.025, 0.0)),
        ];

        let tbar_specs: [(Vec3, Vec3); 4] = [
            (Vec3::new(0.0, 0.032, -2.90), Vec3::new(1.55, 0.05, 0.24)),
            (Vec3::new(0.0, 0.032, 4.20), Vec3::new(1.75, 0.05, 0.24)),
            (Vec3::new(-3.10, 0.032, 0.0), Vec3::new(0.24, 0.05, 1.55)),
            (Vec3::new(3.10, 0.032, 0.0), Vec3::new(0.24, 0.05, 1.55)),
        ];
        let cross_tbars = tbar_specs.map(|(pos, size)| {
            let inner = if size.x > size.z {
                [
                    Vec3::new(pos.x - size.x * 0.44, pos.y + 0.03, pos.z),
                    Vec3::new(pos.x + size.x * 0.44, pos.y + 0.03, pos.z),
                ]
            } else {
                [
                    Vec3::new(pos.x, pos.y + 0.03, pos.z - size.z * 0.44),
                    Vec3::new(pos.x, pos.y + 0.03, pos.z + size.z * 0.44),
                ]
            };
            (Geometry::from(BoxGeometry::new(size.x, size.y, size.z)), pos, inner)
        });

        let y = 0.052;
        let hw = 0.34;
        let cross_rails = vec![
            [Vec3::new(-hw, y, -hw), Vec3::new(hw, y, -hw)],
            [Vec3::new(hw, y, -hw), Vec3::new(hw, y, hw)],
            [Vec3::new(hw, y, hw), Vec3::new(-hw, y, hw)],
            [Vec3::new(-hw, y, hw), Vec3::new(-hw, y, -hw)],
            [Vec3::new(-hw, y, -hw), Vec3::new(-hw, y, -2.80)],
            [Vec3::new(hw, y, -hw), Vec3::new(hw, y, -2.80)],
            [Vec3::new(-hw, y, hw), Vec3::new(-hw, y, 4.10)],
            [Vec3::new(hw, y, hw), Vec3::new(hw, y, 4.10)],
            [Vec3::new(-hw, y, -hw), Vec3::new(-3.00, y, -hw)],
            [Vec3::new(-hw, y, hw), Vec3::new(-3.00, y, hw)],
            [Vec3::new(hw, y, -hw), Vec3::new(3.00, y, -hw)],
            [Vec3::new(hw, y, hw), Vec3::new(3.00, y, hw)],
            [Vec3::new(0.0, y, -0.55), Vec3::new(0.0, y, -2.75)],
            [Vec3::new(0.0, y, 0.55), Vec3::new(0.0, y, 4.05)],
            [Vec3::new(-0.55, y, 0.0), Vec3::new(-2.95, y, 0.0)],
            [Vec3::new(0.55, y, 0.0), Vec3::new(2.95, y, 0.0)],
        ];

        Self {
            time: 0.0,
            subdecadence_t: 0.0,
            cam_yaw: 0.16,
            cam_pitch: 0.68,
            cam_dist: 13.8,
            card_textures: HashMap::new(),
            card_back_decadence: OnceCell::new(),
            card_back_subdecadence: OnceCell::new(),
            flying_cards: Vec::new(),
            particle_seeds,
            geom_table_slab: Geometry::from(CylinderGeometry::new(5.35, 5.5, 0.28, 48)),
            geom_table_rim: Geometry::from(TorusGeometry::new(5.38, 0.09, 8, 56)),
            geom_table_glow: Geometry::from(TorusGeometry::new(5.26, 0.018, 6, 56)),
            polar_grid_segs,
            polar_tick_segs,
            cross_arms,
            cross_tbars,
            cross_rails,
        }
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.cam_yaw -= dx * 0.0055;
        self.cam_pitch = (self.cam_pitch + dy * 0.0045).clamp(0.35, 1.32);
    }

    pub fn zoom(&mut self, delta: f32) {
        self.cam_dist = (self.cam_dist + delta * 0.008).clamp(7.0, 18.0);
    }

    pub fn on_event(&mut self, event: &GameEvent, snapshot: &GameSnapshot) {
        match event {
            GameEvent::Set1CardPlaced {
                player_id,
                station,
                card,
            } => {
                let from = self.player_pos_for_id(player_id, snapshot);
                let to = station_world_pos(*station) + Vec3::new(0.0, 1.15, 0.0);
                self.flying_cards.push(FlyingCard {
                    card: *card,
                    from,
                    to,
                    elapsed: 0.0,
                    duration: 0.65,
                    is_pair: false,
                });
            }
            GameEvent::PairFormed {
                player_id,
                station,
                set2_card,
                ..
            } => {
                let from = self.player_pos_for_id(player_id, snapshot);
                let to = station_world_pos(*station) + Vec3::new(0.32, 1.20, 0.28);
                self.flying_cards.push(FlyingCard {
                    card: *set2_card,
                    from,
                    to,
                    elapsed: 0.0,
                    duration: 0.75,
                    is_pair: true,
                });
            }
            GameEvent::Set2CardUnmatched { player_id, card } => {
                let from = self.player_pos_for_id(player_id, snapshot);
                let idx = snapshot.unmatched_set2.len().saturating_sub(1) as f32;
                let to = Vec3::new(-4.1 + idx * 0.55, 0.45, 3.8);
                self.flying_cards.push(FlyingCard {
                    card: *card,
                    from,
                    to,
                    elapsed: 0.0,
                    duration: 0.65,
                    is_pair: false,
                });
            }
            _ => {}
        }
    }

    fn player_pos_for_id(&self, player_id: &str, snapshot: &GameSnapshot) -> Vec3 {
        let total = snapshot.players.len().max(1);
        if let Some(idx) = snapshot.players.iter().position(|p| p.id == player_id) {
            avatar_rim_pos(idx, total).0
        } else {
            Vec3::new(0.0, 2.2, 5.5)
        }
    }

    fn get_card_texture(&mut self, card: Card, subdecadence: bool) -> Texture2D {
        self.card_textures
            .entry((card, subdecadence))
            .or_insert_with(|| build_card_texture(card, subdecadence))
            .clone()
    }

    fn get_card_back_texture(&self, subdecadence: bool) -> Texture2D {
        if subdecadence {
            self.card_back_subdecadence
                .get_or_init(|| build_card_back_texture(true))
                .clone()
        } else {
            self.card_back_decadence
                .get_or_init(|| build_card_back_texture(false))
                .clone()
        }
    }

    pub fn update_and_build(
        &mut self,
        dt: f32,
        snapshot: &GameSnapshot,
        viewport_w: f32,
        viewport_h: f32,
    ) -> (Scene, Camera, HudProjections) {
        let clamped_dt = dt.clamp(0.0, 0.1);
        self.time += clamped_dt;

        // Smooth palette interpolation between Decadence (#00FF66) and Subdecadence (#FF2040)
        let target_sub = if snapshot.mode == GameMode::Subdecadence {
            1.0
        } else {
            0.0
        };
        self.subdecadence_t += (target_sub - self.subdecadence_t) * (clamped_dt * 4.5).min(1.0);
        let sub_t = self.subdecadence_t;
        let is_sub = snapshot.mode == GameMode::Subdecadence;

        // Advance flying cards
        for fc in &mut self.flying_cards {
            fc.elapsed += clamped_dt;
        }
        self.flying_cards.retain(|fc| fc.elapsed < fc.duration);

        let accent_hex = lerp_hex(0x00FF66, 0xFF2040, sub_t);
        let dim_hex = lerp_hex(0x005524, 0x5A0A18, sub_t);
        let bg_hex = lerp_hex(0x030604, 0x070203, sub_t);

        let mut scene = Scene::new()
            .with_background(bg_hex)
            .with_fog(Fog::new(bg_hex, 13.0, 32.0))
            .with_ambient_light(AmbientLight::new(accent_hex, 0.14))
            .with_hemisphere_light(HemisphereLight::new(accent_hex, 0x040705, 0.28))
            .with_directional_light(
                DirectionalLight::new(Vec3::new(-0.35, 0.9, 0.4), 0.75)
                    .with_color_hex(lerp_hex(0xB8FFD8, 0xFFB8C4, sub_t)),
            );

        // Central moody cyber-occult point light hovering over open center
        scene.add_point_light(PointLight::new(
            Vec3::new(0.0, 2.8, 0.4),
            accent_hex,
            2.6 + 0.3 * (self.time * 2.2).sin(),
            14.0,
        ));

        // 1. Circular Matte-Black Console Table + Polar Coordinate Grid
        self.build_table(&mut scene, accent_hex, dim_hex);

        // 2. Exact Atlantean Cross (open center, 4 T-bars, 5 monolithic pylons)
        self.build_atlantean_cross(&mut scene, accent_hex, dim_hex, sub_t);

        // 3. Subdecadence CCRU Numogram Projection (Zones 0-9, 5 Syzygy bars, Time-Circuit/Warp/Plex)
        if sub_t > 0.03 {
            self.build_numogram_overlay(&mut scene, sub_t, snapshot);
        }

        // 4. Five Monolithic Pylons + Placed Set-1 / Paired Set-2 3D Data-Cards + Oscilloscope Arcs
        self.build_stations_and_cards(&mut scene, snapshot, is_sub, accent_hex);

        // 5. Unmatched Set-2 cards parked cleanly on lower-left console tray
        self.build_unmatched_cards(&mut scene, snapshot, is_sub, accent_hex);

        // 6. Connected Player Avatars around the table rim
        let total_players = snapshot.players.len();
        for (idx, p) in snapshot.players.iter().enumerate() {
            let (pos, yaw) = avatar_rim_pos(idx, total_players);
            let is_active = snapshot.active_player_id.as_deref() == Some(p.id.as_str());
            let chan_prog = snapshot
                .channeling
                .as_ref()
                .filter(|c| c.player_id == p.id)
                .map(|c| c.progress)
                .unwrap_or(0.0);

            add_avatar_to_scene(
                &mut scene,
                p.avatar,
                pos,
                yaw,
                self.time + idx as f32 * 0.9,
                is_active,
                p.volunteering,
                chan_prog,
                accent_hex,
            );
        }

        // 7. Live Channeling Telepresence (energy beam + rising translucent holographic card)
        if let Some(chan) = &snapshot.channeling {
            if chan.progress > 0.01 {
                self.build_channeling_telepresence(&mut scene, snapshot, chan.player_id.as_str(), chan.progress, chan.tilt_x, is_sub, accent_hex);
            }
        }

        // 8. Flying Card Commit Animations
        self.build_flying_cards(&mut scene, is_sub, accent_hex);

        // 9. Rising Ambient Code-Rain / Data Particles
        self.build_particles(&mut scene, accent_hex);

        // Camera with subtle breathing sway
        let aspect = (viewport_w / viewport_h.max(1.0)).max(0.2);
        let sway = (self.time * 0.22).sin() * 0.04;
        let yaw = self.cam_yaw + sway;
        let eye = Vec3::new(
            self.cam_dist * self.cam_pitch.cos() * yaw.sin(),
            self.cam_dist * self.cam_pitch.sin(),
            self.cam_dist * self.cam_pitch.cos() * yaw.cos() + 0.55,
        );
        let target = Vec3::new(0.0, 0.45, 0.40);
        let camera = PerspectiveCamera::new(0.62, aspect, 0.1, 80.0).look_at(eye, target);

        // 10. Project 3D anchors to 2D screen space for CRT HUD callouts & nameplates
        let projections = self.compute_projections(&camera, snapshot, viewport_w, viewport_h);

        (scene, *camera, projections)
    }

    fn build_table(&self, scene: &mut Scene, accent_hex: u32, dim_hex: u32) {
        let table_mat = StandardMaterial::metal_hex(0x070B08, 0.62);
        let rim_mat = StandardMaterial::metal_hex(0x0D1410, 0.35);
        let glow_mat = StandardMaterial::emissive_hex(accent_hex, 1.8);

        // Main circular obsidian console slab (cached Geometry)
        scene.add_mesh(
            Mesh::new(self.geom_table_slab.clone(), table_mat)
                .with_xyz(0.0, -0.15, 0.45),
        );
        // Beveled outer hardware rim
        scene.add_mesh(
            Mesh::new(self.geom_table_rim.clone(), rim_mat).with_transform(
                Transform::from_xyz(0.0, -0.02, 0.45)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            ),
        );
        // Luminous perimeter ring
        scene.add_mesh(
            Mesh::new(self.geom_table_glow.clone(), glow_mat).with_transform(
                Transform::from_xyz(0.0, 0.01, 0.45)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            ),
        );

        // Precomputed 360-degree polar coordinate radar grid on table surface (brighter & crisper)
        scene.add_lines(LineSegments::from_hex(&self.polar_grid_segs, accent_hex, 0.34));

        // Precomputed outer radar tick ring (72 ticks)
        scene.add_lines(LineSegments::from_hex(&self.polar_tick_segs, accent_hex, 0.55));

        // Subtle outer void floor grid beneath the console
        scene.add_lines(
            LineSegments::grid(24.0, 16, dim_hex, 0.24)
                .with_transform(Transform::from_xyz(0.0, -0.32, 0.45)),
        );
    }

    fn build_atlantean_cross(&self, scene: &mut Scene, accent_hex: u32, dim_hex: u32, _sub_t: f32) {
        let arm_mat = StandardMaterial::metal_hex(0x09100C, 0.48);
        let strip_mat = StandardMaterial::emissive_hex(accent_hex, 1.50);

        for (geom, pos) in &self.cross_arms {
            scene.add_mesh(
                Mesh::new(geom.clone(), arm_mat.clone())
                    .with_transform(Transform::from_translation(*pos)),
            );
        }

        // 4 Stark T-bar terminals at North, West, East, Deep-South — sleek matte-black bars
        // with clean 12-edge rectangular neon perimeter (NO diagonal triangle wireframe!) + glowing strip.
        let tbar_sizes: [Vec3; 4] = [
            Vec3::new(1.55, 0.05, 0.24),
            Vec3::new(1.75, 0.05, 0.24),
            Vec3::new(0.24, 0.05, 1.55),
            Vec3::new(0.24, 0.05, 1.55),
        ];
        for (idx, (geom, pos, _inner)) in self.cross_tbars.iter().enumerate() {
            let t = Transform::from_translation(*pos);
            scene.add_mesh(Mesh::new(geom.clone(), arm_mat.clone()).with_transform(t));
            let size = tbar_sizes[idx % tbar_sizes.len()];
            let edges = box_outline_segments(*pos, size + Vec3::splat(0.01));
            scene.add_lines(LineSegments::from_hex(&edges, accent_hex, 1.0));
            let strip_size = if size.x > size.z {
                Vec3::new(size.x * 0.88, 0.012, 0.044)
            } else {
                Vec3::new(0.044, 0.012, size.z * 0.88)
            };
            scene.add_mesh(
                Mesh::new(
                    BoxGeometry::new(strip_size.x, strip_size.y, strip_size.z),
                    strip_mat.clone(),
                )
                .with_transform(Transform::from_translation(*pos + Vec3::new(0.0, 0.028, 0.0))),
            );
        }

        // Illuminated edge-rails along Atlantean Cross arms & OPEN center square
        let ry = 0.048;
        let hw = 0.34;
        let rail_meshes: [(Vec3, Vec3); 12] = [
            (Vec3::new(0.0, ry, -hw), Vec3::new(hw * 2.0 + 0.04, 0.012, 0.032)),
            (Vec3::new(0.0, ry, hw), Vec3::new(hw * 2.0 + 0.04, 0.012, 0.032)),
            (Vec3::new(-hw, ry, 0.0), Vec3::new(0.032, 0.012, hw * 2.0 + 0.04)),
            (Vec3::new(hw, ry, 0.0), Vec3::new(0.032, 0.012, hw * 2.0 + 0.04)),
            (Vec3::new(-hw, ry, -1.60), Vec3::new(0.028, 0.012, 2.40)),
            (Vec3::new(hw, ry, -1.60), Vec3::new(0.028, 0.012, 2.40)),
            (Vec3::new(-hw, ry, 2.22), Vec3::new(0.028, 0.012, 3.74)),
            (Vec3::new(hw, ry, 2.22), Vec3::new(0.028, 0.012, 3.74)),
            (Vec3::new(-1.68, ry, -hw), Vec3::new(2.64, 0.012, 0.028)),
            (Vec3::new(-1.68, ry, hw), Vec3::new(2.64, 0.012, 0.028)),
            (Vec3::new(1.68, ry, -hw), Vec3::new(2.64, 0.012, 0.028)),
            (Vec3::new(1.68, ry, hw), Vec3::new(2.64, 0.012, 0.028)),
        ];
        for (pos, size) in rail_meshes {
            scene.add_mesh(
                Mesh::new(BoxGeometry::new(size.x, size.y, size.z), strip_mat.clone())
                    .with_transform(Transform::from_translation(pos)),
            );
        }

        scene.add_lines(LineSegments::from_hex(&self.cross_rails, accent_hex, 0.95));

        // Parallel inner PCB circuit traces + open center diamond
        let y = 0.054;
        let d = 0.22;
        let traces = [
            [Vec3::new(-0.14, y, -0.55), Vec3::new(-0.14, y, -2.75)],
            [Vec3::new(0.14, y, -0.55), Vec3::new(0.14, y, -2.75)],
            [Vec3::new(-0.14, y, 0.55), Vec3::new(-0.14, y, 4.05)],
            [Vec3::new(0.14, y, 0.55), Vec3::new(0.14, y, 4.05)],
            [Vec3::new(-0.55, y, -0.14), Vec3::new(-2.95, y, -0.14)],
            [Vec3::new(-0.55, y, 0.14), Vec3::new(-2.95, y, 0.14)],
            [Vec3::new(0.55, y, -0.14), Vec3::new(2.95, y, -0.14)],
            [Vec3::new(0.55, y, 0.14), Vec3::new(2.95, y, 0.14)],
            [Vec3::new(0.0, y, -d), Vec3::new(d, y, 0.0)],
            [Vec3::new(d, y, 0.0), Vec3::new(0.0, y, d)],
            [Vec3::new(0.0, y, d), Vec3::new(-d, y, 0.0)],
            [Vec3::new(-d, y, 0.0), Vec3::new(0.0, y, -d)],
        ];
        scene.add_lines(LineSegments::from_hex(&traces, dim_hex, 0.92));
    }

    fn numogram_zone_positions() -> [Vec3; 10] {
        let y = 0.14;
        [
            Vec3::new(2.3, y, 3.7),  // Zone 0 (Plex)
            Vec3::new(-1.5, y, 1.3), // Zone 1 (Time-Circuit)
            Vec3::new(1.5, y, 1.3),  // Zone 2 (Time-Circuit)
            Vec3::new(-2.3, y, -2.9),// Zone 3 (Warp)
            Vec3::new(-1.5, y, 0.2), // Zone 4 (Time-Circuit)
            Vec3::new(1.5, y, 0.2),  // Zone 5 (Time-Circuit)
            Vec3::new(2.3, y, -2.9), // Zone 6 (Warp)
            Vec3::new(-1.5, y, -1.0),// Zone 7 (Time-Circuit)
            Vec3::new(1.5, y, -1.0), // Zone 8 (Time-Circuit)
            Vec3::new(-2.3, y, 3.7), // Zone 9 (Plex)
        ]
    }

    fn build_numogram_overlay(&self, scene: &mut Scene, sub_t: f32, snapshot: &GameSnapshot) {
        let zones = Self::numogram_zone_positions();

        let crimson = 0xFF2040;
        let glow_mat = StandardMaterial::emissive_hex(crimson, 2.5 * sub_t);
        let pulse_mat = StandardMaterial::emissive_hex(0xFF99AA, 3.2 * sub_t);

        for (z_idx, &p) in zones.iter().enumerate() {
            let pulse = 0.20 + 0.025 * (self.time * 3.0 + z_idx as f32).sin();
            scene.add_mesh(
                Mesh::new(TorusGeometry::new(pulse, 0.022, 8, 20), glow_mat.clone()).with_transform(
                    Transform::from_translation(p)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                ),
            );
        }

        let syzygies: [(usize, usize); 5] = [(9, 0), (8, 1), (7, 2), (6, 3), (5, 4)];
        let mut bar_segs = Vec::new();
        for (si, &(a, b)) in syzygies.iter().enumerate() {
            bar_segs.push([zones[a], zones[b]]);
            let is_formed = snapshot.stations.iter().any(|s| {
                s.syzygy
                    .as_ref()
                    .map(|syz| syz.high as usize == a && syz.low as usize == b)
                    .unwrap_or(false)
            });
            let arc_h = if is_formed { 1.15 } else { 0.30 };
            let steps = 12;
            let mut prev = zones[a];
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                let base = zones[a].lerp(zones[b], t);
                let lift = (t * PI).sin() * arc_h;
                let jitter = if step < steps {
                    ((self.time * 16.0 + step as f32 * 2.1 + a as f32).sin())
                        * (if is_formed { 0.14 } else { 0.03 })
                } else {
                    0.0
                };
                let curr = base + Vec3::new(0.0, lift + jitter, 0.0);
                bar_segs.push([prev, curr]);
                prev = curr;
            }
            let u = (self.time * 0.55 + si as f32 * 0.21) % 1.0;
            let spark_pos =
                zones[a].lerp(zones[b], u) + Vec3::new(0.0, (u * PI).sin() * arc_h, 0.0);
            scene.add_mesh(
                Mesh::new(SphereGeometry::new(0.052, 8), pulse_mat.clone())
                    .with_transform(Transform::from_translation(spark_pos)),
            );
        }

        let circuit = [1, 4, 7, 8, 5, 2, 1];
        for w in circuit.windows(2) {
            bar_segs.push([zones[w[0]], zones[w[1]]]);
        }
        let tc_t = (self.time * 0.75) % 6.0;
        let tc_idx = tc_t.floor() as usize;
        let tc_frac = tc_t - tc_idx as f32;
        let tc_pos = zones[circuit[tc_idx]].lerp(zones[circuit[tc_idx + 1]], tc_frac);
        scene.add_mesh(
            Mesh::new(SphereGeometry::new(0.06, 8), pulse_mat.clone())
                .with_transform(Transform::from_translation(tc_pos)),
        );

        bar_segs.push([zones[3], zones[7]]);
        bar_segs.push([zones[6], zones[8]]);
        bar_segs.push([zones[9], zones[1]]);
        bar_segs.push([zones[0], zones[2]]);

        scene.add_lines(LineSegments::from_hex(&bar_segs, crimson, 0.9 * sub_t));
    }

    fn build_stations_and_cards(
        &mut self,
        scene: &mut Scene,
        snapshot: &GameSnapshot,
        is_sub: bool,
        accent_hex: u32,
    ) {
        let pylon_mat = StandardMaterial::metal_hex(0x090E0B, 0.42);
        let next_set1_idx = if snapshot.cards_channeled_in_round < 5 {
            Some(snapshot.cards_channeled_in_round as usize)
        } else {
            None
        };

        for (i, slot) in snapshot.stations.iter().enumerate() {
            let base = station_world_pos(slot.station);
            let is_next_target = next_set1_idx == Some(i)
                && matches!(snapshot.phase, decadence_core::game::GamePhase::AwaitingChannel);
            let is_paired = slot.paired_set2_card.is_some();

            // Dark monolithic Pylon base & vertical pedestal
            scene.add_mesh(
                Mesh::new(BoxGeometry::new(0.56, 0.14, 0.56), pylon_mat.clone())
                    .with_transform(Transform::from_translation(base + Vec3::new(0.0, 0.10, 0.0))),
            );
            scene.add_mesh(
                Mesh::new(BoxGeometry::new(0.38, 0.62, 0.30), pylon_mat.clone())
                    .with_transform(Transform::from_translation(base + Vec3::new(0.0, 0.44, 0.0))),
            );

            // Vertical glowing status strip on front of Pylon
            let led_intensity = if is_paired {
                3.2
            } else if is_next_target {
                2.5 + 1.2 * (self.time * 5.0).sin().abs()
            } else if slot.set1_card.is_some() {
                1.8
            } else {
                0.7
            };
            let led_mat = StandardMaterial::emissive_hex(accent_hex, led_intensity);
            scene.add_mesh(
                Mesh::new(BoxGeometry::new(0.055, 0.36, 0.03), led_mat.clone())
                    .with_transform(Transform::from_translation(base + Vec3::new(0.0, 0.42, 0.16))),
            );

            // Target highlight ring on table around next Set-1 station
            if is_next_target {
                let pulse_r = 0.52 + 0.06 * (self.time * 4.0).sin();
                scene.add_mesh(
                    Mesh::new(TorusGeometry::new(pulse_r, 0.022, 8, 28), led_mat.clone())
                        .with_transform(
                            Transform::from_translation(base + Vec3::new(0.0, 0.06, 0.0))
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        ),
                );
            }

            // Set-1 3D Data-Card held upright in Pylon slot
            if let Some(card) = slot.set1_card {
                let tex = self.get_card_texture(card, is_sub);
                let tex_id = scene.add_texture(tex);
                let card_pos = base + Vec3::new(0.0, 1.22, 0.0);
                self.add_3d_card(
                    scene,
                    card_pos,
                    Quat::IDENTITY,
                    tex_id,
                    accent_hex,
                    if is_paired { 1.1 } else { 0.85 },
                );
            }

            // Paired Set-2 3D Data-Card angled dynamically beside Set-1 + Oscilloscope Pair-Arc!
            if let Some(card2) = slot.paired_set2_card {
                let tex2 = self.get_card_texture(card2, is_sub);
                let tex2_id = scene.add_texture(tex2);
                let card1_top = base + Vec3::new(0.0, 1.72, 0.0);
                let card2_pos = base + Vec3::new(0.54, 1.14, 0.28);
                let card2_top = card2_pos + Vec3::new(0.0, 0.50, 0.0);

                self.add_3d_card(
                    scene,
                    card2_pos,
                    Quat::from_euler(relic::glam::EulerRot::YXZ, -0.28, -0.10, -0.06),
                    tex2_id,
                    accent_hex,
                    1.25,
                );

                // Crackling Oscilloscope Pair-Arc bridging Set-1 and Set-2!
                self.add_oscilloscope_arc(scene, card1_top, card2_top, accent_hex, i as f32 * 1.7);
            }
        }
    }

    fn build_unmatched_cards(
        &mut self,
        scene: &mut Scene,
        snapshot: &GameSnapshot,
        is_sub: bool,
        accent_hex: u32,
    ) {
        for (idx, u) in snapshot.unmatched_set2.iter().enumerate() {
            let tex = self.get_card_texture(u.card, is_sub);
            let tex_id = scene.add_texture(tex);
            let pos = Vec3::new(-3.65 + idx as f32 * 0.72, 0.56, 3.35);
            self.add_3d_card(
                scene,
                pos,
                Quat::from_euler(relic::glam::EulerRot::YXZ, 0.22, -0.25, 0.0),
                tex_id,
                accent_hex,
                0.85,
            );
        }
    }

    fn build_channeling_telepresence(
        &self,
        scene: &mut Scene,
        snapshot: &GameSnapshot,
        player_id: &str,
        progress: f32,
        tilt_x: f32,
        is_sub: bool,
        accent_hex: u32,
    ) {
        let from = self.player_pos_for_id(player_id, snapshot);
        let target_station = if snapshot.cards_channeled_in_round < 5 {
            StationId::from_index(snapshot.cards_channeled_in_round as usize)
                .unwrap_or(StationId::MemoriesAndDreams)
        } else {
            StationId::MemoriesAndDreams
        };
        let target_base = if snapshot.cards_channeled_in_round < 5 {
            station_world_pos(target_station)
        } else {
            Vec3::new(0.0, 0.0, 0.0) // Set-2 rises over the open center!
        };

        // Crackling energy beam from player's avatar to target station
        let beam_end = target_base + Vec3::new(0.0, 0.4 + progress * 1.1, 0.0);
        self.add_oscilloscope_arc(scene, from, beam_end, accent_hex, 9.5);

        // Controlled spectral holographic card (crisp card-back sigil, zero white bloom blow-out!)
        const HOLO_CARD_WGSL: &str = r#"
@fragment fn fs_main(in: VertOut) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let c = textureSample(tex0, tex_sampler, uv);
    let lum = max(c.r, max(c.g, c.b));
    let scan = 0.86 + 0.14 * sin(in.uv.y * 90.0 + scene.time.x * 8.0);
    let boost = select(0.55, model.custom[0].x, lum > 0.14);
    let alpha = select(0.45, 0.96, lum > 0.14) * model.custom[0].y;
    return vec4<f32>(c.rgb * boost * scan, alpha);
}
"#;
        let back_tex = self.get_card_back_texture(is_sub);
        let back_id = scene.add_texture(back_tex);
        let card_pos = target_base
            + Vec3::new(
                tilt_x * 0.45 * progress,
                0.55 + progress * 1.35,
                0.0,
            );
        let card_rot = Quat::from_euler(
            relic::glam::EulerRot::YXZ,
            self.time * 0.85 + tilt_x * 0.4,
            -0.12 * progress,
            -tilt_x * 0.35,
        );
        let scale = 0.55 + 0.45 * progress;
        let holo_shader = ShaderMaterial::from_fragment(HOLO_CARD_WGSL)
            .with_texture(0, back_id)
            .with_uniform(0, [1.45 + progress * 0.45, 0.55 + progress * 0.45, 0.0, 0.0]);
        let front_t = Transform::from_translation(card_pos + card_rot * Vec3::new(0.0, 0.0, 0.015))
            .with_rotation(card_rot * Quat::from_rotation_x(FRAC_PI_2));
        let back_t = Transform::from_translation(card_pos + card_rot * Vec3::new(0.0, 0.0, -0.015))
            .with_rotation(card_rot * Quat::from_rotation_y(PI) * Quat::from_rotation_x(FRAC_PI_2));
        scene.add_mesh(
            Mesh::from_shader(PlaneGeometry::new(0.68 * scale, 1.02 * scale), holo_shader.clone())
                .with_transform(front_t),
        );
        scene.add_mesh(
            Mesh::from_shader(PlaneGeometry::new(0.68 * scale, 1.02 * scale), holo_shader)
                .with_transform(back_t),
        );
        let holo_edges = card_outline_segments(0.70 * scale, 1.04 * scale, 0.032);
        scene.add_lines(
            LineSegments::from_hex(&holo_edges, accent_hex, 0.92)
                .with_transform(Transform::from_translation(card_pos).with_rotation(card_rot)),
        );
    }

    fn build_flying_cards(&mut self, scene: &mut Scene, is_sub: bool, accent_hex: u32) {
        let active_cards: Vec<FlyingCard> = self.flying_cards.clone();
        for fc in active_cards {
            let t = (fc.elapsed / fc.duration).clamp(0.0, 1.0);
            // Smoothstep ease-out
            let ease = 1.0 - (1.0 - t).powi(3);
            let arc_y = (t * PI).sin() * (if fc.is_pair { 2.2 } else { 1.6 });
            let pos = fc.from.lerp(fc.to, ease) + Vec3::new(0.0, arc_y, 0.0);
            let rot = Quat::from_euler(
                relic::glam::EulerRot::YXZ,
                (1.0 - ease) * TAU,
                (1.0 - ease) * 0.6,
                0.0,
            );
            let tex = self.get_card_texture(fc.card, is_sub);
            let tex_id = scene.add_texture(tex);
            self.add_3d_card(scene, pos, rot, tex_id, accent_hex, 1.4);
        }
    }

    fn add_3d_card(
        &self,
        scene: &mut Scene,
        pos: Vec3,
        rot: Quat,
        tex_id: TextureId,
        accent_hex: u32,
        emissive_strength: f32,
    ) {
        const CARD_FACE_WGSL: &str = r#"
@fragment fn fs_main(in: VertOut) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let c = textureSample(tex0, tex_sampler, uv);
    let lum = max(c.r, max(c.g, c.b));
    let boost = select(0.85, model.custom[0].x, lum > 0.14);
    return vec4<f32>(c.rgb * boost, 1.0);
}
"#;
        let t = Transform::from_translation(pos).with_rotation(rot);
        // Dark obsidian card body
        let body = BoxGeometry::new(0.72, 1.06, 0.034);
        scene.add_mesh(
            Mesh::new(body, StandardMaterial::metal_hex(0x040705, 0.55)).with_transform(t),
        );
        // Crisp OLED-style shader card face: deep matte-black background + HDR glowing phosphor numerals
        let boost = (1.65 + emissive_strength * 0.65).clamp(1.6, 2.8);
        let face_shader = ShaderMaterial::from_fragment(CARD_FACE_WGSL)
            .with_texture(0, tex_id)
            .with_uniform(0, [boost, 1.0, 0.0, 0.0]);
        let front_t = Transform::from_translation(pos + rot * Vec3::new(0.0, 0.0, 0.019))
            .with_rotation(rot * Quat::from_rotation_x(FRAC_PI_2));
        scene.add_mesh(
            Mesh::from_shader(PlaneGeometry::new(0.70, 1.04), face_shader.clone())
                .with_transform(front_t),
        );
        // Back face so orbiting behind still shows card cleanly
        let back_t = Transform::from_translation(pos + rot * Vec3::new(0.0, 0.0, -0.019))
            .with_rotation(rot * Quat::from_rotation_y(PI) * Quat::from_rotation_x(FRAC_PI_2));
        scene.add_mesh(
            Mesh::from_shader(PlaneGeometry::new(0.70, 1.04), face_shader).with_transform(back_t),
        );

        // Clean rectangular perimeter border around card (ZERO diagonal triangle lines!)
        let border_edges = card_outline_segments(0.74, 1.08, 0.038);
        scene.add_lines(LineSegments::from_hex(&border_edges, accent_hex, 0.95).with_transform(t));
    }

    fn add_oscilloscope_arc(
        &self,
        scene: &mut Scene,
        a: Vec3,
        b: Vec3,
        accent_hex: u32,
        seed: f32,
    ) {
        let steps = 26;
        let mut main_segs = Vec::with_capacity(steps);
        let mut echo_segs = Vec::with_capacity(steps);
        let mut core_segs = Vec::with_capacity(steps);
        let mut prev_m = a;
        let mut prev_e = a;
        let mut prev_c = a;

        let node_mat = StandardMaterial::emissive_hex(accent_hex, 3.2);
        let white_mat = StandardMaterial::emissive_hex(0xE8FFF0, 2.8);

        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let env = (t * PI).sin();
            let base = a.lerp(b, t);
            let wave1 = (t * 20.0 - self.time * 15.0 + seed).sin() * 0.22 * env;
            let wave2 = (t * 34.0 + self.time * 24.0 + seed * 2.3).cos() * 0.11 * env;
            let lift = env * 1.15;

            let curr_m = base + Vec3::new(wave2 * 0.8, lift + wave1, wave2 * 0.6);
            let curr_e = base + Vec3::new(-wave1 * 0.6, lift * 0.90 - wave2, wave1 * 0.5);
            let curr_c = base + Vec3::new(0.0, lift * 0.96 + wave1 * 0.35, 0.0);
            main_segs.push([prev_m, curr_m]);
            echo_segs.push([prev_e, curr_e]);
            core_segs.push([prev_c, curr_c]);

            // Glowing energy beads along the oscilloscope arc so it reads boldly with HDR bloom
            if i % 3 == 0 && i < steps {
                scene.add_mesh(
                    Mesh::new(SphereGeometry::new(0.036 * (0.6 + env), 8), node_mat.clone())
                        .with_transform(Transform::from_translation(curr_m)),
                );
            }
            if i == steps / 2 {
                scene.add_mesh(
                    Mesh::new(SphereGeometry::new(0.065, 10), white_mat.clone())
                        .with_transform(Transform::from_translation(curr_c)),
                );
            }

            prev_m = curr_m;
            prev_e = curr_e;
            prev_c = curr_c;
        }
        scene.add_lines(LineSegments::from_hex(&main_segs, accent_hex, 1.0));
        scene.add_lines(LineSegments::from_hex(&core_segs, 0xEEFFF5, 0.95));
        scene.add_lines(LineSegments::from_hex(&echo_segs, accent_hex, 0.78));
    }

    fn build_particles(&self, scene: &mut Scene, accent_hex: u32) {
        let pts: Vec<Vec3> = self
            .particle_seeds
            .iter()
            .map(|&[angle, radius, phase, speed]| {
                let y = ((self.time * speed + phase) % 5.5) - 0.3;
                let a = angle + self.time * 0.06;
                Vec3::new(a.cos() * radius, y, a.sin() * radius + 0.45)
            })
            .collect();
        scene.add_points(Points::new(
            pts,
            PointsMaterial::from_hex(accent_hex, 0.055).additive(),
        ));
    }

    fn compute_projections(
        &self,
        camera: &Camera,
        snapshot: &GameSnapshot,
        w: f32,
        h: f32,
    ) -> HudProjections {
        let mut stations = Vec::with_capacity(5);
        for slot in &snapshot.stations {
            let info = slot.station.info();
            let anchor = station_world_pos(slot.station) + Vec3::new(0.0, 0.62, 0.0);
            if let Some([sx, sy]) = camera.project_to_screen(anchor, w, h) {
                let (arc_x, arc_y) = if slot.paired_set2_card.is_some() {
                    let arc_anchor = station_world_pos(slot.station) + Vec3::new(0.28, 2.55, 0.14);
                    camera
                        .project_to_screen(arc_anchor, w, h)
                        .map(|[ax, ay]| (Some(ax), Some(ay)))
                        .unwrap_or((None, None))
                } else {
                    (None, None)
                };
                stations.push(ProjectedStation {
                    number: slot.station.number(),
                    charge: info.charge,
                    name: info.name.to_string(),
                    domain_lord: info.domain_lord.to_string(),
                    x: sx,
                    y: sy,
                    set1: slot.set1_card.map(|c| c.to_string()),
                    set2: slot.paired_set2_card.map(|c| c.to_string()),
                    pair_score: slot.pair_score,
                    syzygy_name: slot.syzygy.as_ref().map(|s| format!("{}::{} {} // {} -> Z{}", s.high, s.low, s.name.to_uppercase(), s.current.to_uppercase(), s.target_zone)),
                    arc_x,
                    arc_y,
                });
            }
        }

        let mut players = Vec::with_capacity(snapshot.players.len());
        let total = snapshot.players.len();
        for (idx, p) in snapshot.players.iter().enumerate() {
            let (pos, _) = avatar_rim_pos(idx, total);
            let anchor = pos + Vec3::new(0.0, 1.12, 0.0);
            if let Some([sx, sy]) = camera.project_to_screen(anchor, w, h) {
                let active = snapshot.active_player_id.as_deref() == Some(p.id.as_str());
                let channeling = snapshot
                    .channeling
                    .as_ref()
                    .filter(|c| c.player_id == p.id)
                    .map(|c| c.progress)
                    .unwrap_or(0.0);
                players.push(ProjectedPlayer {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    avatar_label: p.avatar.label().to_string(),
                    x: sx,
                    y: sy,
                    active,
                    connected: p.connected,
                    volunteering: p.volunteering,
                    channeling,
                });
            }
        }

        let mut numogram_zones = Vec::new();
        if self.subdecadence_t > 0.15 {
            for (z, &pos) in Self::numogram_zone_positions().iter().enumerate() {
                if let Some([sx, sy]) =
                    camera.project_to_screen(pos + Vec3::new(0.0, 0.18, 0.0), w, h)
                {
                    numogram_zones.push(ProjectedZone {
                        zone: z as u8,
                        x: sx,
                        y: sy,
                    });
                }
            }
        }

        HudProjections {
            stations,
            players,
            numogram_zones,
        }
    }
}

/// Clean 12-edge rectangular box outline (no diagonal triangle edges!).
fn box_outline_segments(center: Vec3, size: Vec3) -> Vec<[Vec3; 2]> {
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let hz = size.z * 0.5;
    let c = [
        center + Vec3::new(-hx, -hy, -hz),
        center + Vec3::new(hx, -hy, -hz),
        center + Vec3::new(hx, -hy, hz),
        center + Vec3::new(-hx, -hy, hz),
        center + Vec3::new(-hx, hy, -hz),
        center + Vec3::new(hx, hy, -hz),
        center + Vec3::new(hx, hy, hz),
        center + Vec3::new(-hx, hy, hz),
    ];
    vec![
        [c[0], c[1]], [c[1], c[2]], [c[2], c[3]], [c[3], c[0]],
        [c[4], c[5]], [c[5], c[6]], [c[6], c[7]], [c[7], c[4]],
        [c[0], c[4]], [c[1], c[5]], [c[2], c[6]], [c[3], c[7]],
    ]
}

/// Clean rectangular perimeter frame for a 3D card centered at origin.
fn card_outline_segments(w: f32, h: f32, d: f32) -> Vec<[Vec3; 2]> {
    box_outline_segments(Vec3::ZERO, Vec3::new(w, h, d))
}

fn lerp_hex(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ar = ((a >> 16) & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = (a & 0xFF) as f32;
    let br = ((b >> 16) & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = (b & 0xFF) as f32;
    let r = (ar + (br - ar) * t).round() as u32;
    let g = (ag + (bg - ag) * t).round() as u32;
    let b_ch = (ab + (bb - ab) * t).round() as u32;
    (r << 16) | (g << 8) | b_ch
}
