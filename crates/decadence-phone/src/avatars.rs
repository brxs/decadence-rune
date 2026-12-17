//! The six low-poly cybernetic divination avatars built with Relic primitives & clean edge wireframes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use decadence_core::protocol::AvatarId;
use relic::prelude::*;

/// Palette hex colors for avatar construction.
#[derive(Clone, Copy)]
pub struct AvatarColors {
    pub primary: u32,
    pub dim: u32,
    pub chassis: u32,
}

impl AvatarColors {
    pub const DECADENCE: Self = Self {
        primary: 0x00FF66,
        dim: 0x0B5C2E,
        chassis: 0x0A120D,
    };

    pub const SUBDECADENCE: Self = Self {
        primary: 0xFF2040,
        dim: 0x6B1020,
        chassis: 0x16090B,
    };
}

/// Build the 12 clean outer perimeter edges of a box `(w, h, d)` centered at origin —
/// no diagonal triangle hypotenuse lines slicing across flat faces!
pub fn box_edges(w: f32, h: f32, d: f32) -> Vec<[Vec3; 2]> {
    let hx = w * 0.5;
    let hy = h * 0.5;
    let hz = d * 0.5;

    let b0 = Vec3::new(-hx, -hy, -hz);
    let b1 = Vec3::new(hx, -hy, -hz);
    let b2 = Vec3::new(hx, -hy, hz);
    let b3 = Vec3::new(-hx, -hy, hz);

    let t0 = Vec3::new(-hx, hy, -hz);
    let t1 = Vec3::new(hx, hy, -hz);
    let t2 = Vec3::new(hx, hy, hz);
    let t3 = Vec3::new(-hx, hy, hz);

    vec![
        // Bottom loop
        [b0, b1],
        [b1, b2],
        [b2, b3],
        [b3, b0],
        // Top loop
        [t0, t1],
        [t1, t2],
        [t2, t3],
        [t3, t0],
        // Vertical corners
        [b0, t0],
        [b1, t1],
        [b2, t2],
        [b3, t3],
    ]
}

/// Build the 8 clean edges of a 4-sided pyramid (4 base edges + 4 apex edges).
fn pyramid4_edges(radius: f32, height: f32) -> Vec<[Vec3; 2]> {
    let hy = height * 0.5;
    let apex = Vec3::new(0.0, hy, 0.0);
    let c: [Vec3; 4] = std::array::from_fn(|i| {
        let a = i as f32 * FRAC_PI_2;
        Vec3::new(a.cos() * radius, -hy, a.sin() * radius)
    });
    vec![
        [c[0], c[1]],
        [c[1], c[2]],
        [c[2], c[3]],
        [c[3], c[0]],
        [c[0], apex],
        [c[1], apex],
        [c[2], apex],
        [c[3], apex],
    ]
}

/// Add the selected 3D Divination Avatar to `scene` under `parent` group, animated by `time`.
pub fn build_avatar(
    scene: &mut Scene,
    parent: Group,
    avatar: AvatarId,
    colors: AvatarColors,
    time: f32,
) {
    let dark_mat = StandardMaterial::metal_hex(colors.chassis, 0.32);
    let glow_mat = StandardMaterial::emissive_hex(colors.primary, 2.2);
    let soft_glow = StandardMaterial::emissive_hex(colors.primary, 1.25);

    match avatar {
        AvatarId::HangedNode => {
            // 01 // HANGED_NODE: suspended inverted dark crystal/obelisk prism + tether frame
            let body_geom = BoxGeometry::new(0.58, 1.05, 0.58);
            scene.add_mesh_to(
                parent,
                Mesh::new(body_geom, dark_mat.clone()).with_xyz(0.0, 0.15, 0.0),
            );
            scene.add_lines_to(
                parent,
                LineSegments::from_hex(&box_edges(0.585, 1.055, 0.585), colors.primary, 0.95)
                    .with_xyz(0.0, 0.15, 0.0),
            );

            // Inverted 4-sided pyramid tip pointing down (clean 8 edges, no diagonals)
            let tip_geom = ConeGeometry::new(0.41, 0.58, 4);
            let tip_rot = Quat::from_rotation_x(PI) * Quat::from_rotation_y(PI * 0.25);
            scene.add_mesh_to(
                parent,
                Mesh::new(tip_geom, dark_mat.clone())
                    .with_xyz(0.0, -0.66, 0.0)
                    .with_rotation(tip_rot),
            );
            scene.add_lines_to(
                parent,
                LineSegments::from_hex(&pyramid4_edges(0.415, 0.585), colors.primary, 0.95)
                    .with_xyz(0.0, -0.66, 0.0)
                    .with_rotation(tip_rot),
            );

            // Glowing internal core strip
            scene.add_mesh_to(
                parent,
                Mesh::new(BoxGeometry::new(0.12, 0.82, 0.61), glow_mat.clone())
                    .with_xyz(0.0, 0.12, 0.0),
            );

            // Top suspension crossbar & tethers
            let bar_geom = BoxGeometry::new(1.15, 0.07, 0.07);
            scene.add_mesh_to(
                parent,
                Mesh::new(bar_geom, dark_mat).with_xyz(0.0, 1.02, 0.0),
            );
            scene.add_lines_to(
                parent,
                LineSegments::from_hex(&box_edges(1.155, 0.075, 0.075), colors.primary, 0.85)
                    .with_xyz(0.0, 1.02, 0.0),
            );

            let tethers = [
                [Vec3::new(-0.45, 1.0, 0.0), Vec3::new(-0.29, 0.68, 0.29)],
                [Vec3::new(0.45, 1.0, 0.0), Vec3::new(0.29, 0.68, 0.29)],
                [Vec3::new(-0.45, 1.0, 0.0), Vec3::new(-0.29, 0.68, -0.29)],
                [Vec3::new(0.45, 1.0, 0.0), Vec3::new(0.29, 0.68, -0.29)],
                [Vec3::new(0.0, 1.02, 0.0), Vec3::new(0.0, 1.45, 0.0)],
            ];
            scene.add_lines_to(parent, LineSegments::from_hex(&tethers, colors.primary, 0.8));
        }

        AvatarId::AstrolabeGyro => {
            // 02 // ASTROLABE_GYRO: counter-rotating nested torus gyroscope rings + glowing core
            let ring_specs = [
                (0.95, 0.055, Quat::from_rotation_x(time * 0.7)),
                (
                    0.76,
                    0.05,
                    Quat::from_rotation_y(time * -1.1) * Quat::from_rotation_z(0.65),
                ),
                (
                    0.56,
                    0.045,
                    Quat::from_rotation_z(time * 1.45) * Quat::from_rotation_x(1.1),
                ),
            ];
            for (r, tube, rot) in ring_specs {
                let geom = TorusGeometry::new(r, tube, 10, 36);
                scene.add_mesh_to(
                    parent,
                    Mesh::new(geom, dark_mat.clone())
                        .with_xyz(0.0, 0.15, 0.0)
                        .with_rotation(rot),
                );
                // Clean centerline circle instead of noisy triangulated torus wireframe
                let mut circle = Vec::with_capacity(48);
                let steps = 48usize;
                for i in 0..steps {
                    let a0 = (i as f32 / steps as f32) * TAU;
                    let a1 = ((i + 1) as f32 / steps as f32) * TAU;
                    circle.push([
                        Vec3::new(a0.cos() * (r + tube + 0.01), a0.sin() * (r + tube + 0.01), 0.0),
                        Vec3::new(a1.cos() * (r + tube + 0.01), a1.sin() * (r + tube + 0.01), 0.0),
                    ]);
                }
                scene.add_lines_to(
                    parent,
                    LineSegments::from_hex(&circle, colors.primary, 0.9)
                        .with_xyz(0.0, 0.15, 0.0)
                        .with_rotation(rot),
                );
            }

            // Equatorial compass ring
            let mut eq_ring = Vec::with_capacity(48);
            for i in 0..48 {
                let a0 = (i as f32 / 48.0) * TAU;
                let a1 = ((i + 1) as f32 / 48.0) * TAU;
                eq_ring.push([
                    Vec3::new(a0.cos() * 1.08, 0.15, a0.sin() * 1.08),
                    Vec3::new(a1.cos() * 1.08, 0.15, a1.sin() * 1.08),
                ]);
            }
            scene.add_lines_to(parent, LineSegments::from_hex(&eq_ring, colors.primary, 0.75));

            // Pulsing central core orb
            let pulse = 1.0 + 0.12 * (time * 4.0).sin();
            scene.add_mesh_to(
                parent,
                Mesh::new(SphereGeometry::new(0.22 * pulse, 16), glow_mat)
                    .with_xyz(0.0, 0.15, 0.0),
            );
        }

        AvatarId::OpticPyramid => {
            // 03 // OPTIC_PYRAMID: floating 4-sided pyramid with concentric glowing optic lens
            let pyr_geom = ConeGeometry::new(0.95, 1.45, 4);
            let pyr_rot = Quat::from_rotation_y(PI * 0.25);
            scene.add_mesh_to(
                parent,
                Mesh::new(pyr_geom, dark_mat.clone())
                    .with_xyz(0.0, 0.2, 0.0)
                    .with_rotation(pyr_rot),
            );
            scene.add_lines_to(
                parent,
                LineSegments::from_hex(&pyramid4_edges(0.96, 1.46), colors.primary, 0.95)
                    .with_xyz(0.0, 0.2, 0.0)
                    .with_rotation(pyr_rot),
            );

            // Optic iris ring & pupil on the front (+Z) and back (-Z) faces
            for z_sign in [1.0_f32, -1.0_f32] {
                let iris = TorusGeometry::new(0.24, 0.032, 8, 24);
                scene.add_mesh_to(
                    parent,
                    Mesh::new(iris, soft_glow.clone())
                        .with_xyz(0.0, 0.08, z_sign * 0.43)
                        .with_rotation(Quat::from_rotation_x(-z_sign * 0.42)),
                );
                scene.add_mesh_to(
                    parent,
                    Mesh::new(SphereGeometry::new(0.11, 12), glow_mat.clone())
                        .with_xyz(0.0, 0.08, z_sign * 0.47),
                );
            }

            // Floating wireframe square shadow base beneath pyramid
            let base = [
                [Vec3::new(-0.7, -0.68, -0.7), Vec3::new(0.7, -0.68, -0.7)],
                [Vec3::new(0.7, -0.68, -0.7), Vec3::new(0.7, -0.68, 0.7)],
                [Vec3::new(0.7, -0.68, 0.7), Vec3::new(-0.7, -0.68, 0.7)],
                [Vec3::new(-0.7, -0.68, 0.7), Vec3::new(-0.7, -0.68, -0.7)],
            ];
            scene.add_lines_to(parent, LineSegments::from_hex(&base, colors.primary, 0.6));
        }

        AvatarId::DualHelixSig => {
            // 04 // DUAL_HELIX_SIG: twin-strand vertical cybernetic DNA ladder
            let steps = 14usize;
            let height = 1.9_f32;
            let radius = 0.48_f32;
            let mut strand_lines = Vec::with_capacity(steps * 3);
            let mut prev_a: Option<Vec3> = None;
            let mut prev_b: Option<Vec3> = None;

            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let y = -height * 0.5 + t * height + 0.15;
                let angle = t * TAU * 1.35 + time * 0.8;
                let pa = Vec3::new(angle.cos() * radius, y, angle.sin() * radius);
                let pb = Vec3::new(-pa.x, y, -pa.z);

                if let Some(a0) = prev_a {
                    strand_lines.push([a0, pa]);
                }
                if let Some(b0) = prev_b {
                    strand_lines.push([b0, pb]);
                }
                if i % 2 == 0 {
                    strand_lines.push([pa, pb]);
                    scene.add_mesh_to(
                        parent,
                        Mesh::new(SphereGeometry::new(0.065, 8), glow_mat.clone())
                            .with_position(pa),
                    );
                    scene.add_mesh_to(
                        parent,
                        Mesh::new(SphereGeometry::new(0.065, 8), soft_glow.clone())
                            .with_position(pb),
                    );
                } else {
                    scene.add_mesh_to(
                        parent,
                        Mesh::new(BoxGeometry::new(0.11, 0.08, 0.11), dark_mat.clone())
                            .with_position(pa),
                    );
                    scene.add_mesh_to(
                        parent,
                        Mesh::new(BoxGeometry::new(0.11, 0.08, 0.11), dark_mat.clone())
                            .with_position(pb),
                    );
                }

                prev_a = Some(pa);
                prev_b = Some(pb);
            }
            scene.add_lines_to(
                parent,
                LineSegments::from_hex(&strand_lines, colors.primary, 0.95),
            );
        }

        AvatarId::SplitCapacitor => {
            // 05 // SPLIT_CAPACITOR: twin opposing dark capacitor slabs with crackling energy arc
            let plate_geom = BoxGeometry::new(0.42, 1.35, 0.72);
            let plate_edges = box_edges(0.425, 1.355, 0.725);
            let sep = 0.44 + 0.04 * (time * 3.0).sin();

            for x_sign in [-1.0_f32, 1.0_f32] {
                let x = x_sign * sep;
                scene.add_mesh_to(
                    parent,
                    Mesh::new(plate_geom.clone(), dark_mat.clone()).with_xyz(x, 0.15, 0.0),
                );
                scene.add_lines_to(
                    parent,
                    LineSegments::from_hex(&plate_edges, colors.primary, 0.95)
                        .with_xyz(x, 0.15, 0.0),
                );
                let cap = BoxGeometry::new(0.32, 0.12, 0.56);
                scene.add_mesh_to(
                    parent,
                    Mesh::new(cap.clone(), dark_mat.clone()).with_xyz(x, 0.88, 0.0),
                );
                scene.add_mesh_to(
                    parent,
                    Mesh::new(cap, dark_mat.clone()).with_xyz(x, -0.58, 0.0),
                );
            }

            // Glowing central plasma core column
            scene.add_mesh_to(
                parent,
                Mesh::new(
                    CylinderGeometry::new(0.08, 0.08, 1.15, 10),
                    glow_mat.clone(),
                )
                .with_xyz(0.0, 0.15, 0.0),
            );

            // Crackling zigzag arcs bridging the gap
            let mut arcs = Vec::new();
            for bolt in 0..5 {
                let y_base = -0.35 + bolt as f32 * 0.25;
                let jitter_y = ((time * 14.0 + bolt as f32 * 2.1).sin()) * 0.1;
                let jitter_z = ((time * 11.0 + bolt as f32 * 3.7).cos()) * 0.18;
                let left = Vec3::new(-sep + 0.21, y_base, 0.0);
                let mid = Vec3::new(0.0, y_base + jitter_y, jitter_z);
                let right = Vec3::new(sep - 0.21, y_base - jitter_y * 0.5, 0.0);
                arcs.push([left, mid]);
                arcs.push([mid, right]);
            }
            scene.add_lines_to(parent, LineSegments::from_hex(&arcs, colors.primary, 1.0));
        }

        AvatarId::OwlDroneRadar => {
            // 06 // OWL_DRONE_RADAR: faceted angular owl head + glowing eyes + flanking radar dishes
            let head_geom = BoxGeometry::new(0.92, 0.78, 0.72);
            scene.add_mesh_to(
                parent,
                Mesh::new(head_geom, dark_mat.clone()).with_xyz(0.0, 0.18, 0.0),
            );
            scene.add_lines_to(
                parent,
                LineSegments::from_hex(&box_edges(0.925, 0.785, 0.725), colors.primary, 0.95)
                    .with_xyz(0.0, 0.18, 0.0),
            );

            // Angular ear tufts
            let ear_geom = ConeGeometry::new(0.22, 0.48, 4);
            let ear_edges = pyramid4_edges(0.225, 0.485);
            for x_sign in [-1.0_f32, 1.0_f32] {
                let rot = Quat::from_rotation_z(-x_sign * 0.35);
                scene.add_mesh_to(
                    parent,
                    Mesh::new(ear_geom.clone(), dark_mat.clone())
                        .with_xyz(x_sign * 0.42, 0.72, 0.05)
                        .with_rotation(rot),
                );
                scene.add_lines_to(
                    parent,
                    LineSegments::from_hex(&ear_edges, colors.primary, 0.9)
                        .with_xyz(x_sign * 0.42, 0.72, 0.05)
                        .with_rotation(rot),
                );
            }

            // Glowing optic eyes
            for x_sign in [-1.0_f32, 1.0_f32] {
                scene.add_mesh_to(
                    parent,
                    Mesh::new(SphereGeometry::new(0.14, 12), glow_mat.clone())
                        .with_xyz(x_sign * 0.24, 0.22, 0.37),
                );
            }

            // Sharp beak
            let beak_geom = ConeGeometry::new(0.12, 0.28, 4);
            scene.add_mesh_to(
                parent,
                Mesh::new(beak_geom, soft_glow.clone())
                    .with_xyz(0.0, 0.0, 0.42)
                    .with_rotation(Quat::from_rotation_x(PI)),
            );

            // Twin flanking radar dishes
            let dish_geom = ConeGeometry::new(0.32, 0.2, 8);
            let sweep = (time * 1.8).sin() * 0.25;
            for x_sign in [-1.0_f32, 1.0_f32] {
                let dish_rot =
                    Quat::from_rotation_z(x_sign * FRAC_PI_2) * Quat::from_rotation_x(sweep);
                scene.add_mesh_to(
                    parent,
                    Mesh::new(dish_geom.clone(), dark_mat.clone())
                        .with_xyz(x_sign * 0.88, 0.16, 0.05)
                        .with_rotation(dish_rot),
                );
                // Clean dish rim ring
                let mut rim = Vec::with_capacity(16);
                for i in 0..16 {
                    let a0 = (i as f32 / 16.0) * TAU;
                    let a1 = ((i + 1) as f32 / 16.0) * TAU;
                    rim.push([
                        Vec3::new(a0.cos() * 0.325, -0.1, a0.sin() * 0.325),
                        Vec3::new(a1.cos() * 0.325, -0.1, a1.sin() * 0.325),
                    ]);
                }
                scene.add_lines_to(
                    parent,
                    LineSegments::from_hex(&rim, colors.primary, 0.9)
                        .with_xyz(x_sign * 0.88, 0.16, 0.05)
                        .with_rotation(dish_rot),
                );
                let strut = [[
                    Vec3::new(x_sign * 0.46, 0.16, 0.05),
                    Vec3::new(x_sign * 0.82, 0.16, 0.05),
                ]];
                scene.add_lines_to(
                    parent,
                    LineSegments::from_hex(&strut, colors.primary, 0.85),
                );
            }
        }
    }

    // Clean glowing pedestal ring below the avatar (single crisp circle, no triangulated torus)
    let mut ped = Vec::with_capacity(48);
    for i in 0..48 {
        let a0 = (i as f32 / 48.0) * TAU;
        let a1 = ((i + 1) as f32 / 48.0) * TAU;
        ped.push([
            Vec3::new(a0.cos() * 1.18, -0.92, a0.sin() * 1.18),
            Vec3::new(a1.cos() * 1.18, -0.92, a1.sin() * 1.18),
        ]);
    }
    scene.add_lines_to(parent, LineSegments::from_hex(&ped, colors.dim, 0.72));
}
