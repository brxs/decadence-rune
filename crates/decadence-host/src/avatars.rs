use std::f32::consts::{FRAC_PI_2, PI, TAU};

use decadence_core::protocol::AvatarId;
use relic::prelude::*;

/// Build one of the 6 distinct low-poly Cybernetic Divination Avatars into `scene`
/// at `base_pos`, facing inward toward the table center (`look_yaw`), with live
/// animation parameters (`time`, `active`, `volunteering`, `channel_progress`, `accent_hex`).
pub fn add_avatar_to_scene(
    scene: &mut Scene,
    avatar: AvatarId,
    base_pos: Vec3,
    look_yaw: f32,
    time: f32,
    active: bool,
    volunteering: bool,
    channel_progress: f32,
    accent_hex: u32,
) {
    let glow_mult = if channel_progress > 0.01 {
        2.2 + channel_progress * 3.0
    } else if active {
        2.0 + 0.5 * (time * 4.0).sin()
    } else if volunteering {
        1.8 + 0.9 * (time * 7.0).sin().abs()
    } else {
        1.15
    };

    // Keep oscillation frequency constant (never multiply `time` by a varying `channel_progress`,
    // which causes phase jumps / violent teleporting as the player drags).
    let bob = (time * 1.8).sin() * (0.08 + channel_progress * 0.04);
    let lift = channel_progress * 0.55 + if active { 0.14 } else { 0.0 };
    let pos = base_pos + Vec3::new(0.0, bob + lift, 0.0);

    let base_spin = if active { 0.72 } else { 0.45 };
    let rot_y = look_yaw + time * base_spin + channel_progress * 1.85;

    let root = scene.add_group(
        "avatar_root",
        Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(rot_y)),
    );

    let obsidian = StandardMaterial::metal_hex(0x0A100D, 0.38);
    let emissive = StandardMaterial::emissive_hex(accent_hex, glow_mult);
    let wire_opacity = (0.65 + channel_progress * 0.35).min(1.0);

    match avatar {
        AvatarId::HangedNode => {
            // Inverted obsidian prism suspended inside wireframe cage
            let core_geom = Geometry::from(CylinderGeometry::new(0.28, 0.28, 0.72, 6));
            scene.add_mesh_to(root, Mesh::new(core_geom.clone(), obsidian.clone()));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&core_geom, accent_hex, wire_opacity),
            );
            // Lower inverted point cone
            let tip = Geometry::from(ConeGeometry::new(0.28, 0.42, 6));
            let tip_t = Transform::from_xyz(0.0, -0.57, 0.0)
                .with_rotation(Quat::from_rotation_x(PI));
            scene.add_mesh_to(root, Mesh::new(tip.clone(), obsidian.clone()).with_transform(tip_t));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&tip, accent_hex, wire_opacity).with_transform(tip_t),
            );
            // Upper suspension cap + glowing tether
            let cap = Geometry::from(ConeGeometry::new(0.28, 0.24, 6));
            let cap_t = Transform::from_xyz(0.0, 0.48, 0.0);
            scene.add_mesh_to(root, Mesh::new(cap, obsidian).with_transform(cap_t));
            scene.add_mesh_to(
                root,
                Mesh::new(CylinderGeometry::new(0.025, 0.025, 0.65, 6), emissive.clone())
                    .with_xyz(0.0, 0.85, 0.0),
            );
            // Outer diamond wireframe cage
            let cage_r = 0.50;
            let mut segs = Vec::new();
            for i in 0..4 {
                let a0 = i as f32 * FRAC_PI_2;
                let a1 = (i + 1) as f32 * FRAC_PI_2;
                let p0 = Vec3::new(a0.cos() * cage_r, 0.0, a0.sin() * cage_r);
                let p1 = Vec3::new(a1.cos() * cage_r, 0.0, a1.sin() * cage_r);
                let top = Vec3::new(0.0, 0.78, 0.0);
                let bot = Vec3::new(0.0, -0.82, 0.0);
                segs.push([p0, p1]);
                segs.push([p0, top]);
                segs.push([p0, bot]);
            }
            scene.add_lines_to(root, LineSegments::from_hex(&segs, accent_hex, wire_opacity));
        }

        AvatarId::AstrolabeGyro => {
            // Three nested counter-rotating gyroscopic rings + glowing core orb
            scene.add_mesh_to(
                root,
                Mesh::new(SphereGeometry::new(0.18, 12), emissive.clone()),
            );
            let r1 = TorusGeometry::new(0.56, 0.032, 8, 28);
            let r2 = TorusGeometry::new(0.44, 0.028, 8, 24);
            let r3 = TorusGeometry::new(0.32, 0.024, 8, 20);

            let t1 = Transform::IDENTITY.with_rotation(Quat::from_euler(
                relic::glam::EulerRot::XYZ,
                FRAC_PI_2 + time * 0.7,
                time * 0.3,
                0.0,
            ));
            let t2 = Transform::IDENTITY.with_rotation(Quat::from_euler(
                relic::glam::EulerRot::XYZ,
                0.5,
                time * -1.1,
                time * 0.8,
            ));
            let t3 = Transform::IDENTITY.with_rotation(Quat::from_euler(
                relic::glam::EulerRot::XYZ,
                time * 1.4,
                0.3,
                FRAC_PI_2,
            ));

            scene.add_mesh_to(root, Mesh::new(r1.clone(), obsidian.clone()).with_transform(t1));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&Geometry::from(r1), accent_hex, wire_opacity)
                    .with_transform(t1),
            );
            scene.add_mesh_to(root, Mesh::new(r2, emissive.clone()).with_transform(t2));
            scene.add_mesh_to(root, Mesh::new(r3, obsidian).with_transform(t3));
        }

        AvatarId::OpticPyramid => {
            // Matte-black 4-sided pyramid with luminous wireframe + floating glowing eye
            let pyr = Geometry::from(ConeGeometry::new(0.58, 0.86, 4));
            let pyr_t = Transform::from_xyz(0.0, 0.05, 0.0)
                .with_rotation(Quat::from_rotation_y(PI * 0.25));
            scene.add_mesh_to(root, Mesh::new(pyr.clone(), obsidian.clone()).with_transform(pyr_t));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&pyr, accent_hex, wire_opacity).with_transform(pyr_t),
            );
            // Glowing optic eye socket on front face
            scene.add_mesh_to(
                root,
                Mesh::new(SphereGeometry::new(0.14, 14), emissive.clone())
                    .with_xyz(0.0, -0.02, 0.34),
            );
            scene.add_mesh_to(
                root,
                Mesh::new(TorusGeometry::new(0.20, 0.022, 8, 20), emissive.clone())
                    .with_xyz(0.0, -0.02, 0.36),
            );
            // Floating capstone ring
            scene.add_mesh_to(
                root,
                Mesh::new(TorusGeometry::new(0.22, 0.02, 8, 16), emissive.clone())
                    .with_transform(
                        Transform::from_xyz(0.0, 0.56, 0.0)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    ),
            );
        }

        AvatarId::DualHelixSig => {
            // Double-helix cybernetic sigil with glowing rungs and dual strands
            let steps = 10;
            let height = 1.15;
            let radius = 0.28;
            let mut segs = Vec::new();
            let mut prev_a: Option<Vec3> = None;
            let mut prev_b: Option<Vec3> = None;
            for i in 0..steps {
                let f = i as f32 / (steps - 1) as f32;
                let y = -height * 0.5 + f * height;
                let angle = f * TAU * 1.25 + time * 1.5;
                let pa = Vec3::new(angle.cos() * radius, y, angle.sin() * radius);
                let pb = Vec3::new((angle + PI).cos() * radius, y, (angle + PI).sin() * radius);

                scene.add_mesh_to(
                    root,
                    Mesh::new(SphereGeometry::new(0.06, 8), emissive.clone())
                        .with_transform(Transform::from_translation(pa)),
                );
                scene.add_mesh_to(
                    root,
                    Mesh::new(SphereGeometry::new(0.06, 8), obsidian.clone())
                        .with_transform(Transform::from_translation(pb)),
                );
                // Rung connecting strand A and B
                segs.push([pa, pb]);
                if let Some(la) = prev_a {
                    segs.push([la, pa]);
                }
                if let Some(lb) = prev_b {
                    segs.push([lb, pb]);
                }
                prev_a = Some(pa);
                prev_b = Some(pb);
            }
            scene.add_lines_to(root, LineSegments::from_hex(&segs, accent_hex, wire_opacity));
        }

        AvatarId::SplitCapacitor => {
            // Twin matte-black capacitor halves with crackling energy arc in center gap
            let half_geom = Geometry::from(BoxGeometry::new(0.24, 0.86, 0.44));
            let left_t = Transform::from_xyz(-0.26, 0.0, 0.0);
            let right_t = Transform::from_xyz(0.26, 0.0, 0.0);
            scene.add_mesh_to(root, Mesh::new(half_geom.clone(), obsidian.clone()).with_transform(left_t));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&half_geom, accent_hex, wire_opacity).with_transform(left_t),
            );
            scene.add_mesh_to(root, Mesh::new(half_geom.clone(), obsidian).with_transform(right_t));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&half_geom, accent_hex, wire_opacity).with_transform(right_t),
            );

            // Glowing central plasma core + crackling zig-zag arcs
            scene.add_mesh_to(
                root,
                Mesh::new(CylinderGeometry::new(0.045, 0.045, 0.72, 8), emissive.clone()),
            );
            let mut arcs = Vec::new();
            for i in 0..6 {
                let y0 = -0.32 + i as f32 * 0.12;
                let jitter = ((time * 18.0 + i as f32 * 2.7).sin()) * 0.07;
                arcs.push([Vec3::new(-0.14, y0, 0.0), Vec3::new(0.0, y0 + jitter, 0.05)]);
                arcs.push([Vec3::new(0.0, y0 + jitter, 0.05), Vec3::new(0.14, y0, 0.0)]);
            }
            scene.add_lines_to(root, LineSegments::from_hex(&arcs, accent_hex, 1.0));
        }

        AvatarId::OwlDroneRadar => {
            // Angular cyber-owl chassis with glowing eyes, ear crests, and twin radar dishes
            let head = Geometry::from(CylinderGeometry::new(0.36, 0.28, 0.50, 6));
            scene.add_mesh_to(root, Mesh::new(head.clone(), obsidian.clone()));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&head, accent_hex, wire_opacity),
            );
            // Glowing twin eyes
            scene.add_mesh_to(
                root,
                Mesh::new(SphereGeometry::new(0.085, 10), emissive.clone())
                    .with_xyz(-0.14, 0.05, 0.28),
            );
            scene.add_mesh_to(
                root,
                Mesh::new(SphereGeometry::new(0.085, 10), emissive.clone())
                    .with_xyz(0.14, 0.05, 0.28),
            );
            // Brow crests
            let crest = BoxGeometry::new(0.22, 0.07, 0.14);
            scene.add_mesh_to(
                root,
                Mesh::new(crest.clone(), obsidian.clone()).with_transform(
                    Transform::from_xyz(-0.20, 0.30, 0.12)
                        .with_rotation(Quat::from_rotation_z(-0.45)),
                ),
            );
            scene.add_mesh_to(
                root,
                Mesh::new(crest, obsidian.clone()).with_transform(
                    Transform::from_xyz(0.20, 0.30, 0.12)
                        .with_rotation(Quat::from_rotation_z(0.45)),
                ),
            );
            // Twin side radar dishes
            let dish = Geometry::from(ConeGeometry::new(0.22, 0.14, 8));
            let ld = Transform::from_xyz(-0.56, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_z(-FRAC_PI_2));
            let rd = Transform::from_xyz(0.56, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_z(FRAC_PI_2));
            scene.add_mesh_to(root, Mesh::new(dish.clone(), obsidian.clone()).with_transform(ld));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&dish, accent_hex, wire_opacity).with_transform(ld),
            );
            scene.add_mesh_to(root, Mesh::new(dish.clone(), obsidian).with_transform(rd));
            scene.add_lines_to(
                root,
                LineSegments::wireframe(&dish, accent_hex, wire_opacity).with_transform(rd),
            );
        }
    }

    // Active / Channeling / Volunteer holographic halo ring underneath avatar
    if active || volunteering || channel_progress > 0.01 {
        thread_local! {
            static AVATAR_HALO_TORUS: Geometry =
                Geometry::from(TorusGeometry::new(1.0, 0.035, 8, 32));
        }
        let ring_r = 0.62 + channel_progress * 0.28 + (time * 3.0).sin() * 0.03;
        let halo_geom = AVATAR_HALO_TORUS.with(Clone::clone);
        scene.add_mesh_to(
            root,
            Mesh::new(halo_geom, emissive).with_transform(
                Transform::from_xyz(0.0, -0.68, 0.0)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::splat(ring_r)),
            ),
        );
    }
}
