//! Relic 3D scene composition for the Phone Controller (Onboarding Avatar Preview + Ritual Deck).

use std::cell::OnceCell;
use std::f32::consts::TAU;

use decadence_core::deck::GameMode;
use decadence_core::protocol::AvatarId;
use relic::prelude::*;

use crate::avatars::{AvatarColors, box_edges, build_avatar};
use crate::card_tex::{CardPalette, build_card_texture};

/// Custom WGSL hologram/OLED shader for the matte-black data-card face:
/// zero blown-out specular hotspot, crisp circuit traces, subtle CRT scanlines,
/// and dynamic emissive charge pulse as `swipe_progress` climbs `0.0 -> 1.0`.
const CARD_SHADER_WGSL: &str = r#"
@fragment
fn fs_main(in: VertOut) -> @location(0) vec4<f32> {
    let tex = textureSample(tex0, tex_sampler, in.uv);
    let accent = model.custom[0].rgb;
    let charge = model.custom[1].x;
    let gyro_x = model.custom[1].y;
    let gyro_y = model.custom[1].z;
    let awaken = model.custom[1].w;
    let is_top = step(0.5, in.world_normal.y);

    // Subtle animated CRT scanlines across the card face
    let scan = 0.90 + 0.10 * sin(in.uv.y * 180.0 - scene.time.x * 5.0);
    // Faint vertical energy sweep rising up the card while channeling
    let sweep_y = fract(scene.time.x * 0.85);
    let sweep = exp(-abs(in.uv.y - sweep_y) * 18.0) * (0.12 + charge * 0.45) * awaken;
    // Ignition scan-wave sweeping bottom -> top as a newly revealed card awakens into summoning mode
    let ignite_front = smoothstep(awaken - 0.18, awaken + 0.04, in.uv.y);
    let lit_region = 1.0 - ignite_front;
    let ignite_band = exp(-abs(in.uv.y - awaken) * 22.0) * sin(awaken * 3.14159) * 1.15;
    // Holographic foil sheen driven by phone gyroscope tilt
    let sheen_pos = clamp(0.5 + gyro_x * 0.45 + gyro_y * 0.25, 0.0, 1.0);
    let diag = (in.uv.x * 0.72 + in.uv.y * 0.28);
    let sheen = exp(-abs(diag - sheen_pos) * 11.0) * (0.08 + (abs(gyro_x) + abs(gyro_y)) * 0.34) * awaken;

    // Separate bright phosphor circuit traces from matte-black OLED substrate
    let luma = max(tex.r, max(tex.g, tex.b));
    let trace_mask = smoothstep(0.08, 0.45, luma);

    // Crisp matte-black body + luminous HDR circuit lines igniting smoothly as awaken rises 0 -> 1
    let body = tex.rgb * (0.34 + 0.22 * awaken);
    let trace_boost = (0.18 + 0.97 * lit_region * awaken) + charge * 1.15;
    let glow_terms = accent * (sweep + sheen + ignite_band) * (0.28 + trace_mask * 0.85);
    let face_col = (body + tex.rgb * trace_mask * trace_boost + glow_terms) * scan;

    // Dark metallic card edges/sides with subtle accent rim
    let edge_col = accent * (0.04 + 0.08 * awaken + charge * 0.25 + ignite_band * 0.35);
    let col = mix(edge_col, face_col, is_top);
    return vec4<f32>(col, 1.0);
}
"#;

/// Static wireframes/geometries cached once at startup, plus lazily-baked procedural card textures
/// so Frame-1 onboarding skips rasterizing 4 unused 256×384 RGBA8 textures.
pub struct CachedAssets {
    card_green_idle: OnceCell<Texture2D>,
    card_green_active: OnceCell<Texture2D>,
    card_red_idle: OnceCell<Texture2D>,
    card_red_active: OnceCell<Texture2D>,
    pub geom_altar_disc: Geometry,
    pub geom_card: Geometry,
    pub polar_grid_segments: Vec<[Vec3; 2]>,
    pub polar_tick_segments: Vec<[Vec3; 2]>,
    pub card_box_edges: Vec<[Vec3; 2]>,
    pub card_aura_edges: Vec<[Vec3; 2]>,
}

const CARD_W: f32 = 1.65;
const CARD_H: f32 = 0.048;
const CARD_D: f32 = 2.42;

impl CachedAssets {
    pub fn new() -> Self {
        let (polar_grid_segments, polar_tick_segments) = build_polar_altar_segments();
        Self {
            card_green_idle: OnceCell::new(),
            card_green_active: OnceCell::new(),
            card_red_idle: OnceCell::new(),
            card_red_active: OnceCell::new(),
            geom_altar_disc: Geometry::from(CylinderGeometry::new(3.65, 3.65, 0.04, 64)),
            geom_card: Geometry::from(BoxGeometry::new(CARD_W, CARD_H, CARD_D)),
            polar_grid_segments,
            polar_tick_segments,
            card_box_edges: box_edges(CARD_W + 0.008, CARD_H + 0.006, CARD_D + 0.008),
            card_aura_edges: box_edges(CARD_W + 0.11, CARD_H + 0.02, CARD_D + 0.11),
        }
    }

    pub fn card_texture(&self, subdecadence: bool, active: bool) -> Texture2D {
        match (subdecadence, active) {
            (false, false) => self
                .card_green_idle
                .get_or_init(|| build_card_texture(CardPalette::DECADENCE, false, None))
                .clone(),
            (false, true) => self
                .card_green_active
                .get_or_init(|| build_card_texture(CardPalette::DECADENCE, true, None))
                .clone(),
            (true, false) => self
                .card_red_idle
                .get_or_init(|| build_card_texture(CardPalette::SUBDECADENCE, false, None))
                .clone(),
            (true, true) => self
                .card_red_active
                .get_or_init(|| build_card_texture(CardPalette::SUBDECADENCE, true, None))
                .clone(),
        }
    }
}

/// Visual mode and animation parameters passed into `build_phone_scene` each frame.
pub struct SceneParams {
    pub onboarding: bool,
    pub selected_avatar: AvatarId,
    pub mode: GameMode,
    pub time: f32,
    pub is_my_turn: bool,
    /// Number of cards remaining in the deck (scales stack thickness).
    pub deck_remaining: u8,
    /// Current normalized swipe progress `0.0..=1.0` (smoothed).
    pub swipe_progress: f32,
    /// Current horizontal tilt `-1.0..=1.0` (smoothed).
    pub tilt_x: f32,
    /// Phone gyroscope left/right tilt `-1.0..=1.0` (smoothed).
    pub gyro_x: f32,
    /// Phone gyroscope front/back tilt `-1.0..=1.0` (smoothed).
    pub gyro_y: f32,
    /// Launch animation progress `0.0..=1.0` when a card was just committed (`0.0` = inactive).
    pub launch_anim: f32,
    /// Smooth awakening animation `0.0..=1.0` as the next top card glows & rises into summoning mode.
    pub awaken_anim: f32,
    /// Commit flash intensity `0.0..=1.0` decaying after launch.
    pub commit_flash: f32,
    /// Whether the user is holding the deck to pulse volunteer (`!is_my_turn`).
    pub volunteering: bool,
    /// Aspect ratio (`width / height`) for the perspective camera.
    pub aspect: f32,
}

/// Build the polar coordinate circle altar wireframes + 72-step outer degree ticks (`Y = 0` plane).
fn build_polar_altar_segments() -> (Vec<[Vec3; 2]>, Vec<[Vec3; 2]>) {
    let mut grid = Vec::with_capacity(320);
    let rings = [1.05_f32, 1.65, 2.30, 2.95, 3.65];
    let circle_steps = 64usize;

    for &r in &rings {
        for i in 0..circle_steps {
            let a0 = (i as f32 / circle_steps as f32) * TAU;
            let a1 = ((i + 1) as f32 / circle_steps as f32) * TAU;
            grid.push([
                Vec3::new(a0.cos() * r, 0.0, a0.sin() * r),
                Vec3::new(a1.cos() * r, 0.0, a1.sin() * r),
            ]);
        }
    }

    // 16 radial spokes from inner ring to outer ring
    let spokes = 16usize;
    for i in 0..spokes {
        let a = (i as f32 / spokes as f32) * TAU;
        let r0 = if i % 2 == 0 { 1.05 } else { 1.65 };
        let r1 = 3.65;
        grid.push([
            Vec3::new(a.cos() * r0, 0.0, a.sin() * r0),
            Vec3::new(a.cos() * r1, 0.0, a.sin() * r1),
        ]);
    }

    // 72 crisp degree tick marks around the outer compass ring + 36 inner reticle ticks
    let mut ticks = Vec::with_capacity(112);
    for i in 0..72 {
        let a = (i as f32 / 72.0) * TAU;
        let major = i % 6 == 0;
        let r0 = if major { 3.38 } else { 3.50 };
        let r1 = 3.65;
        ticks.push([
            Vec3::new(a.cos() * r0, 0.004, a.sin() * r0),
            Vec3::new(a.cos() * r1, 0.004, a.sin() * r1),
        ]);
    }
    for i in 0..36 {
        let a = (i as f32 / 36.0) * TAU;
        let r0 = 2.18;
        let r1 = 2.30;
        ticks.push([
            Vec3::new(a.cos() * r0, 0.004, a.sin() * r0),
            Vec3::new(a.cos() * r1, 0.004, a.sin() * r1),
        ]);
    }

    (grid, ticks)
}

/// Build the Relic `Scene` and `Camera` for the current frame.
pub fn build_phone_scene(assets: &CachedAssets, p: &SceneParams) -> (Scene, Camera) {
    let sub = p.mode == GameMode::Subdecadence;
    let bg_hex: u32 = if sub { 0x080203 } else { 0x020604 };
    let primary_hex: u32 = if sub { 0xFF2040 } else { 0x00FF66 };
    let dim_hex: u32 = if sub { 0x6B1222 } else { 0x0D6633 };
    let slab_hex: u32 = if sub { 0x120709 } else { 0x070F0B };

    let mut scene = Scene::new()
        .with_background(bg_hex)
        .with_hemisphere_light(HemisphereLight::new(primary_hex, 0x040705, 0.45))
        .with_directional_light(
            DirectionalLight::new(Vec3::new(-0.35, 0.85, 0.55), 0.90)
                .with_color_hex(if sub { 0xFF889A } else { 0x88FFBB }),
        );

    // Core altar uplight (positioned slightly behind/above deck to avoid harsh front glare)
    let uplight_intensity = if p.commit_flash > 0.01 {
        3.0 + p.commit_flash * 5.0
    } else if p.is_my_turn {
        2.2 + 0.6 * (p.time * 3.2).sin() + p.swipe_progress * 2.0
    } else if p.volunteering {
        3.2 + 1.2 * (p.time * 9.0).sin()
    } else {
        1.4
    };
    scene.add_point_light(PointLight::new(
        Vec3::new(0.0, 2.2, -1.2),
        primary_hex,
        uplight_intensity,
        10.0,
    ));

    // Rotating polar wireframe altar floor with crisp degree tick ring
    let altar_group = scene.add_group(
        "polar_altar",
        Transform::from_xyz(0.0, -1.05, 0.0)
            .with_rotation(Quat::from_rotation_y(p.time * if sub { -0.14 } else { 0.09 })),
    );
    let altar_opacity = if p.is_my_turn || p.onboarding {
        0.68
    } else if p.volunteering {
        0.85
    } else {
        0.44
    };
    scene.add_lines_to(
        altar_group,
        LineSegments::from_hex(&assets.polar_grid_segments, primary_hex, altar_opacity),
    );
    scene.add_lines_to(
        altar_group,
        LineSegments::from_hex(
            &assets.polar_tick_segments,
            primary_hex,
            (altar_opacity + 0.22).min(0.98),
        ),
    );

    // Subtle dark circular altar disc underneath the wireframe
    scene.add_mesh_to(
        altar_group,
        Mesh::new(
            assets.geom_altar_disc.clone(),
            StandardMaterial::dielectric_hex(slab_hex, 0.88),
        )
        .with_xyz(0.0, -0.04, 0.0),
    );

    if p.onboarding {
        // === ONBOARDING MODE: Live rotating 3D Divination Avatar preview ===
        // Rim light behind & above the avatar for sleek dimensional silhouettes
        scene.add_point_light(PointLight::new(
            Vec3::new(1.8, 2.4, -2.4),
            primary_hex,
            3.6,
            10.0,
        ));
        scene.add_point_light(PointLight::new(
            Vec3::new(-1.8, 0.6, 2.2),
            if sub { 0xFF6680 } else { 0x66FFAA },
            1.6,
            8.0,
        ));

        let avatar_colors = if sub {
            AvatarColors::SUBDECADENCE
        } else {
            AvatarColors::DECADENCE
        };
        let bob = (p.time * 1.9).sin() * 0.09;
        let avatar_group = scene.add_group(
            "avatar_preview",
            Transform::from_xyz(0.0, 0.42 + bob, 0.0)
                .with_rotation(Quat::from_rotation_y(p.time * 0.65)),
        );
        build_avatar(&mut scene, avatar_group, p.selected_avatar, avatar_colors, p.time);

        // Ambient orbiting phosphor motes
        let mut pts = Vec::with_capacity(64);
        for i in 0..64 {
            let fi = i as f32;
            let angle = fi * 0.73 + p.time * (0.25 + (i % 5) as f32 * 0.06);
            let r = 1.45 + (fi * 1.37).sin().abs() * 1.5;
            let y = -0.8 + ((fi * 0.19 + p.time * 0.35) % 2.9);
            pts.push(Vec3::new(angle.cos() * r, y, angle.sin() * r));
        }
        scene.add_points(Points::new(
            pts,
            PointsMaterial::from_hex(primary_hex, 0.055)
                .with_opacity(0.85)
                .additive(),
        ));

        // Pulled back ~18% so all 6 avatars frame cleanly above the onboarding panel
        let cam = Camera::perspective(
            Vec3::new(0.0, 1.45, 6.15),
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::Y,
            0.76,
            p.aspect.max(0.3),
            0.1,
            60.0,
        );
        return (scene, cam);
    }

    // === RITUAL DECK MODE ===
    let card_tex_idle = scene.add_texture(assets.card_texture(sub, false));
    let card_geom = &assets.geom_card;

    let stack_count = (p.deck_remaining as usize).clamp(4, 14);
    let base_y = -0.96_f32;
    let step_y = 0.058_f32;

    let stack_mat = StandardMaterial::dielectric_hex(slab_hex, 0.82)
        .with_albedo_map(card_tex_idle);
    let edge_glow_opacity = if p.is_my_turn {
        0.55 + 0.22 * (p.time * 3.5).sin()
    } else if p.volunteering {
        0.75 + 0.22 * (p.time * 9.0).sin()
    } else {
        0.34
    };

    // Build static lower stack with clean 12-edge rectangular outlines (no diagonals!)
    for i in 0..stack_count.saturating_sub(1) {
        let y = base_y + i as f32 * step_y;
        let jitter_rot = ((i as f32 * 1.7).sin()) * 0.016;
        let rot = Quat::from_rotation_y(jitter_rot);
        scene.add_mesh(
            Mesh::new(card_geom.clone(), stack_mat.clone())
                .with_xyz(0.0, y, 0.0)
                .with_rotation(rot),
        );
        if i % 2 == 0 || i == stack_count - 2 {
            scene.add_lines(
                LineSegments::from_hex(&assets.card_box_edges, dim_hex, edge_glow_opacity)
                    .with_xyz(0.0, y, 0.0)
                    .with_rotation(rot),
            );
        }
    }

    // Active top card transform (rests flush on stack -> glows & rises smoothly into summoning mode -> launches off top)
    let top_rest_y = base_y + (stack_count.saturating_sub(1)) as f32 * step_y;
    let prev_top_surface = base_y + (stack_count.saturating_sub(2)) as f32 * step_y + CARD_H * 0.5;
    let aw_t = p.awaken_anim.clamp(0.0, 1.0);
    // Smooth cubic ease-out for silky levitation & ignition
    let aw = 1.0 - (1.0 - aw_t).powi(3);
    let idle_hover = 0.035 * (1.0 + (p.time * 2.8).sin()) * aw;

    let (top_pos, top_rot, show_top) = if p.launch_anim > 0.001 {
        let t = p.launch_anim.clamp(0.0, 1.0);
        let ease = t * t;
        let pos = Vec3::new(
            p.tilt_x * 0.50 * (1.0 - t),
            top_rest_y + 1.25 + ease * 5.8,
            -0.45 - ease * 3.6,
        );
        let rot = Quat::from_rotation_x(0.76 + ease * 0.55)
            * Quat::from_rotation_z(-p.tilt_x * 0.25 * (1.0 - t));
        (pos, rot, t < 0.96)
    } else {
        let prog = p.swipe_progress.clamp(0.0, 1.0);
        let target_pitch = (0.10 + prog * 0.68 + p.gyro_y * 0.22).clamp(-0.18, 0.96);
        let pitch = target_pitch * aw + (p.gyro_y * 0.05) * (1.0 - aw);
        let roll = (-p.tilt_x * (0.12 + prog * 0.22) - p.gyro_x * 0.28) * aw;
        let yaw = (p.tilt_x * 0.07 + p.gyro_x * 0.14) * aw;
        // Guarantee tilted card corners never intersect the stack underneath at any awaken stage
        let tilt_drop = (CARD_D * 0.5) * pitch.sin().abs()
            + (CARD_W * 0.5) * roll.sin().abs()
            + (CARD_H * 0.5) * pitch.cos().abs();
        let clear_y = (prev_top_surface + tilt_drop + 0.05 * aw).max(top_rest_y);
        let y = clear_y + idle_hover + prog * 0.92;
        let pos = Vec3::new(
            (p.tilt_x * 0.48 * (0.35 + prog * 0.65) + p.gyro_x * 0.16) * aw,
            y,
            -prog * 0.45,
        );
        let rot = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(pitch)
            * Quat::from_rotation_z(roll);
        (pos, rot, true)
    };

    if show_top {
        let top_group = scene.add_group(
            "active_card",
            Transform::from_translation(top_pos).with_rotation(top_rot),
        );

        let shader_awaken = if p.launch_anim > 0.001 { 1.0 } else { aw };
        if shader_awaken > 0.01 {
            let card_tex_active = scene.add_texture(assets.card_texture(sub, true));
            let shader = ShaderMaterial::from_fragment(CARD_SHADER_WGSL)
                .with_texture(0, card_tex_active)
                .with_uniform_color_hex(0, primary_hex, 1.0)
                .with_uniform(
                    1,
                    [
                        p.swipe_progress.max(p.commit_flash),
                        p.gyro_x,
                        p.gyro_y,
                        shader_awaken,
                    ],
                );
            scene.add_mesh_to(top_group, Mesh::from_shader(card_geom.clone(), shader));
        } else {
            scene.add_mesh_to(top_group, Mesh::new(card_geom.clone(), stack_mat));
        }

        // Clean 12-edge rectangular border igniting smoothly as the card awakens
        let awake_pulse = (aw_t * std::f32::consts::PI).sin() * 0.35;
        let border_alpha = if p.is_my_turn || shader_awaken > 0.01 {
            (0.32 + 0.48 * aw + 0.20 * aw * (p.time * 5.0).sin() + awake_pulse)
                .max(p.swipe_progress)
                .clamp(0.0, 1.0)
        } else if p.volunteering {
            0.88
        } else {
            0.38
        };
        scene.add_lines_to(
            top_group,
            LineSegments::from_hex(&assets.card_box_edges, primary_hex, border_alpha),
        );

        // Expanding phosphor ignition halo while the card is glowing into summoning mode
        if p.launch_anim <= 0.001 && p.is_my_turn && aw_t > 0.02 && aw_t < 0.98 {
            let halo_scale = 1.0 + aw_t * 0.14;
            let halo_alpha = (1.0 - aw_t) * (aw_t * 3.0).min(1.0) * 0.92;
            scene.add_lines_to(
                top_group,
                LineSegments::from_hex(&assets.card_aura_edges, primary_hex, halo_alpha)
                    .with_transform(
                        Transform::from_xyz(0.0, aw_t * 0.12, 0.0)
                            .with_scale(Vec3::new(halo_scale, 1.0, halo_scale)),
                    ),
            );
        }

        // Glowing outer aura bezel when channeling
        if p.is_my_turn && (p.swipe_progress > 0.02 || p.launch_anim > 0.01) {
            scene.add_lines_to(
                top_group,
                LineSegments::from_hex(
                    &assets.card_aura_edges,
                    primary_hex,
                    (0.35 + p.swipe_progress * 0.65).clamp(0.0, 1.0),
                ),
            );
        }
    }

    // Richer vertical code-rain data-streams & phosphor sparks connecting deck -> lifted card
    let trail_strength = p.swipe_progress.max(p.launch_anim).max(p.commit_flash);
    if trail_strength > 0.03 {
        let mut trail_lines = Vec::with_capacity(44);
        let mut trail_pts = Vec::with_capacity(108);

        let stream_count = if trail_strength >= 0.72 { 36 } else { 28 };
        let span_y = (top_pos.y - top_rest_y).max(0.8) + 0.9 + trail_strength * 1.2;

        for i in 0..stream_count {
            let fi = i as f32;
            let col_x = ((fi * 1.618).sin()) * 0.88 + p.tilt_x * 0.22;
            let col_z = ((fi * 2.414).cos()) * 1.05 - trail_strength * 0.18;
            let speed = 2.0 + (i % 6) as f32 * 0.45 + trail_strength * 1.4;
            let phase = (p.time * speed + fi * 0.37) % 1.0;
            let y0 = top_rest_y + phase * span_y;
            let len = 0.22 + trail_strength * 0.62;
            trail_lines.push([Vec3::new(col_x, y0, col_z), Vec3::new(col_x, y0 + len, col_z)]);
            trail_pts.push(Vec3::new(col_x, y0 + len, col_z));
        }

        // Extra rising sparks swirling around the lifted card
        let spark_count = if trail_strength >= 0.72 { 72 } else { 48 };
        for i in 0..spark_count {
            let fi = i as f32;
            let a = fi * 0.67 + p.time * (1.2 + trail_strength * 1.1);
            let r = 0.68 + (fi * 0.91).sin().abs() * 1.05;
            let y = top_rest_y + ((p.time * 2.1 + fi * 0.11) % 1.0) * (span_y + 0.8);
            trail_pts.push(Vec3::new(a.cos() * r, y, a.sin() * r));
        }

        scene.add_lines(LineSegments::from_hex(
            &trail_lines,
            primary_hex,
            (0.32 + trail_strength * 0.66).clamp(0.2, 0.98),
        ));
        scene.add_points(Points::new(
            trail_pts,
            PointsMaterial::from_hex(primary_hex, 0.055 + trail_strength * 0.04)
                .with_opacity(0.92)
                .additive(),
        ));
    }

    // Volunteer pulse expanding concentric rings when holding the deck off-turn
    if p.volunteering && !p.is_my_turn {
        for ring_idx in 0..3 {
            let phase = (p.time * 1.35 + ring_idx as f32 / 3.0) % 1.0;
            let radius = 1.15 + phase * 2.55;
            let alpha = (1.0 - phase) * 0.95;
            let mut ring = Vec::with_capacity(48);
            for i in 0..48 {
                let a0 = (i as f32 / 48.0) * TAU;
                let a1 = ((i + 1) as f32 / 48.0) * TAU;
                ring.push([
                    Vec3::new(a0.cos() * radius, 0.0, a0.sin() * radius),
                    Vec3::new(a1.cos() * radius, 0.0, a1.sin() * radius),
                ]);
            }
            scene.add_lines(
                LineSegments::from_hex(&ring, primary_hex, alpha)
                    .with_xyz(0.0, top_rest_y + 0.08 + phase * 0.45, 0.0),
            );
        }
    }

    // Ambient subtle floating dust motes in the void
    let mut ambient_pts = Vec::with_capacity(40);
    for i in 0..40 {
        let fi = i as f32;
        let a = fi * 0.92 + p.time * 0.14;
        let r = 1.6 + (fi * 1.13).sin().abs() * 2.2;
        let y = -0.85 + ((fi * 0.27 + p.time * 0.18) % 3.4);
        ambient_pts.push(Vec3::new(a.cos() * r, y, a.sin() * r));
    }
    scene.add_points(Points::new(
        ambient_pts,
        PointsMaterial::from_hex(primary_hex, 0.042)
            .with_opacity(0.55)
            .additive(),
    ));

    // Camera framed to show the full 3D card stack, glowing polar altar rings & ticks,
    // and lifted card cleanly below the top HUD banner even at CH_SYNC 1.00
    let cam = Camera::perspective(
        Vec3::new(0.0, 4.35, 6.75),
        Vec3::new(0.0, 0.30, 0.0),
        Vec3::Y,
        0.78,
        p.aspect.max(0.3),
        0.1,
        60.0,
    );

    (scene, cam)
}
