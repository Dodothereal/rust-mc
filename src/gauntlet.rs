//! Camera-space leatherwork. Shaft, cradled block and empty-handed poses
//! share one wrist but not the same finger or thumb positions. Each cue is
//! purely visual. Item debit and world contact remain simulation events.
use super::*;
use crate::hold::Gesture;

pub(super) fn model(g: &Game) -> Kind {
    g.motion.model(g.pack.active().kind)
}
fn cradle(k: Kind) -> bool {
    k.solid()
        || matches!(
            k,
            Bar | Meal | Prism | Skiff | Oilcap | Slicker | Waders | Boots
        )
}
pub(super) fn rest(k: Kind) -> Quat {
    if cradle(k) {
        Quat::from_rotation_y(0.33) * Quat::from_rotation_z(-0.027) * Quat::from_rotation_x(0.114)
    } else if k == Air {
        Quat::from_rotation_y(0.16) * Quat::from_rotation_x(-0.08) * Quat::from_rotation_z(0.29)
    } else if matches!(k, Pick | Ax | Spade) {
        Quat::from_rotation_y(0.82) * Quat::from_rotation_z(0.21) * Quat::from_rotation_x(-0.035)
    } else {
        Quat::from_rotation_y(0.61) * Quat::from_rotation_z(0.13) * Quat::from_rotation_x(-0.18)
    }
}
pub(super) fn gesture(g: &Game, mut arm: Rig) -> Rig {
    let Some((kind, _, t)) = g.motion.cue else {
        return arm;
    };
    let wave = |a: f32, b: f32| smooth(t / a) * (1. - smooth((t - b) / (1. - b)));
    if g.motion.gathering(g.pack.active().kind).is_some() {
        // Make space without changing the item's transform relative to the palm.
        let yield_to_left = wave(0.37, 0.48);
        arm.grip += vec3(0.040, -0.036, -0.024) * yield_to_left;
        arm.elbow += vec3(0.027, -0.029, 0.) * yield_to_left;
        arm.rot *= Quat::from_rotation_z(-0.104 * yield_to_left);
        return arm;
    }
    let (to, twist, rise) = match kind {
        Gesture::Present | Gesture::Pour => {
            let drop = if kind == Gesture::Pour { 0.037 } else { 0. };
            (
                vec3(0.154, -0.175 - drop, -0.853),
                Quat::from_rotation_y(0.4)
                    * Quat::from_rotation_z(0.36)
                    * Quat::from_rotation_x(-0.39),
                wave(0.29, 0.38),
            )
        }
        Gesture::Eat => {
            let nibble = (t * std::f32::consts::TAU * 3.).cos();
            (
                vec3(0.068, -0.225 + 0.021 * nibble, -0.426),
                Quat::from_rotation_y(0.105)
                    * Quat::from_rotation_z(0.36)
                    * Quat::from_rotation_x(0.12 * nibble),
                wave(0.27, 0.72),
            )
        }
        Gesture::Reach | Gesture::Collect => {
            let grab = if kind == Gesture::Reach { 0.0 } else { 0.063 };
            (
                vec3(0.088, -0.086 - grab, -0.911),
                Quat::from_rotation_y(0.29)
                    * Quat::from_rotation_z(0.91)
                    * Quat::from_rotation_x(-0.68),
                wave(0.31, 0.41),
            )
        }
    };
    arm.grip = arm.grip.lerp(to, rise);
    arm.rot = arm.rot.slerp(twist, rise);
    arm.elbow = arm.elbow.lerp(vec3(0.411, -0.382, -0.324), rise);
    arm
}
const BASE: u32 = 0x53332d;
const FABRIC: u32 = 0x74422e;
const LEATHER: u32 = 0x9d5734;
const LIGHT: u32 = 0xc07847;
const SKIN: u32 = 0xd98b5f;
const EDGE: u32 = 0xefbc7e;
const THREAD: u32 = 0xe6b975;
pub(super) fn palm(m: &mut Joint<'_>, g: &Game, k: Kind) {
    let fist = if k == Air {
        if g.motion.cue.is_some() {
            0.06
        } else {
            (g.swing * 4.4).min(1.)
        }
    } else if cradle(k) {
        0.42
    } else {
        1.
    };
    let idle = (g.time * 1.9).sin() * 0.06;
    let grip = if k == Air {
        0.68 + 0.32 * fist + idle * (1. - fist)
    } else {
        fist
    };
    glove(m, k, grip);
}
fn glove(m: &mut Joint<'_>, k: Kind, grip: f32) {
    // The saddle above the wrist and the two edges of the leather glove.
    m.part(vec3(0.014, -0.012, 0.045), vec3(0.146, 0.139, 0.095), BASE);
    m.part(
        vec3(0.041, -0.014, 0.002),
        vec3(0.097, 0.145, 0.124),
        FABRIC,
    );
    m.part(
        vec3(0.066, -0.013, -0.047),
        vec3(0.046, 0.136, 0.067),
        LEATHER,
    );
    m.part(vec3(0.03, 0.053, 0.014), vec3(0.104, 0.02, 0.085), LIGHT);
    // Four staggered knuckles and four separately curling fingertip links.
    for i in 0..4 {
        let j = i as f32;
        let y = 0.037 - j * 0.035;
        let digit = if i == 3 {
            0.88
        } else if i == 0 {
            0.966
        } else {
            1.
        };
        let curl = grip * (0.89 + 0.036 * j);
        let mut finger = m.child(
            vec3(0.049, y, -0.053),
            Quat::from_rotation_y(-0.96 + curl * 0.87),
        );
        finger.part(
            vec3(-0.032 * digit, 0., 0.),
            vec3(0.081 * digit, 0.032, 0.052),
            if i % 2 == 0 { LIGHT } else { LEATHER },
        );
        finger.part(
            vec3(-0.043, 0.001, -0.024),
            vec3(0.02, 0.018, 0.006),
            THREAD,
        );
        let mut pad = finger.child(
            vec3(-0.07 * digit, 0., 0.),
            Quat::from_rotation_y(curl * 1.36),
        );
        pad.part(vec3(-0.021, 0., -0.002), vec3(0.064, 0.031, 0.05), FABRIC);
        pad.part(
            vec3(-0.035, 0., -0.019),
            vec3(0.044, 0.033, 0.019),
            if i == 3 { LEATHER } else { LIGHT },
        );
        pad.part(vec3(-0.041, 0., 0.004), vec3(0.026, 0.027, 0.05), SKIN);
        pad.part(vec3(-0.056, 0., 0.011), vec3(0.011, 0.022, 0.021), EDGE);
    }
    let low = if cradle(k) { 0.006 } else { 0. };
    let mut thumb = m.child(
        vec3(-0.053, 0.006 + low, 0.042),
        Quat::from_rotation_z(-0.22 + 0.37 * (1. - grip)),
    );
    thumb.part(
        vec3(-0.01, 0.009, -0.012),
        vec3(0.059, 0.064, 0.082),
        LEATHER,
    );
    thumb.part(
        vec3(-0.037, 0.012, -0.006),
        vec3(0.011, 0.038, 0.069),
        FABRIC,
    );
    let mut tip = thumb.child(
        vec3(-0.017, 0.022, -0.045),
        Quat::from_rotation_y(-0.47 * grip),
    );
    tip.part(vec3(0., 0.001, -0.021), vec3(0.047, 0.047, 0.068), SKIN);
    tip.part(vec3(0., 0.026, -0.034), vec3(0.027, 0.004, 0.029), EDGE);
    tip.part(vec3(0., 0., 0.004), vec3(0.051, 0.05, 0.017), BASE);
}
/// Folded storm clothes: match the wearable oilskin, piping and linings on
/// the paper doll rather than displaying the default world-material cube.
pub(super) fn clothes(m: &mut Joint<'_>, k: Kind) {
    let edge = 0x5d3529;
    let brass = 0xffcf65;
    let shell = 0xd98b30;
    let shine = 0xfebf49;
    let fibre = 0x447275;
    match k {
        Oilcap => {
            m.part(vec3(0., 0.22, 0.), vec3(0.69, 0.07, 0.67), edge);
            m.part(vec3(0., 0.26, 0.), vec3(0.72, 0.052, 0.7), shine);
            m.part(vec3(0., 0.35, 0.), vec3(0.51, 0.16, 0.52), shell);
            m.part(vec3(0., 0.31, 0.), vec3(0.52, 0.07, 0.53), fibre);
            m.part(vec3(0., 0.44, 0.), vec3(0.39, 0.07, 0.4), shine);
            m.part(vec3(-0.2, 0.31, 0.27), vec3(0.08, 0.08, 0.03), brass);
        }
        Boots => {
            for side in [-1., 1.] {
                let x = 0.15 * side;
                m.part(vec3(x, 0.06, 0.), vec3(0.26, 0.09, 0.52), 0x362b2d);
                m.part(vec3(x, 0.155, 0.), vec3(0.25, 0.13, 0.5), 0x8a4c34);
                m.part(vec3(x, 0.3, -0.092), vec3(0.23, 0.28, 0.24), edge);
                m.part(vec3(x, 0.42, -0.092), vec3(0.255, 0.085, 0.28), shell);
                m.part(vec3(x, 0.464, -0.092), vec3(0.175, 0.01, 0.19), 0x34282c);
                for z in [0.05, 0.115] {
                    m.part(vec3(x, 0.23, z), vec3(0.2, 0.03, 0.025), brass);
                }
            }
        }
        Slicker | Waders => {
            let (cloth, lapel) = if k == Slicker {
                (shell, shine)
            } else {
                (0x335158, fibre)
            };
            for (j, w) in [0.56, 0.59, 0.57].into_iter().enumerate() {
                let y = 0.09 + j as f32 * 0.102;
                m.part(vec3(0., y, 0.), vec3(w, 0.099, 0.42), cloth);
                m.part(vec3(0., y + 0.026, 0.21), vec3(w, 0.03, 0.02), lapel);
            }
            for side in [-1., 1.] {
                m.part(
                    vec3(0.13 * side, 0.348, 0.),
                    vec3(0.115, 0.043, 0.42),
                    lapel,
                );
                m.part(
                    vec3(0.13 * side, 0.374, 0.118),
                    vec3(0.057, 0.016, 0.045),
                    brass,
                );
            }
            m.part(vec3(0., 0.353, -0.124), vec3(0.124, 0.065, 0.123), fibre);
        }
        _ => unreachable!(),
    }
}
pub(super) fn held(out: &mut Geometry, g: &Game, arm: &Rig, k: Kind, working: bool) {
    let mut hand = Joint {
        g: out,
        p: arm.grip,
        q: arm.rot,
        s: 0.91,
        flags: GHOST,
    };
    palm(&mut hand, g, k);
    let mut at = arm.grip + arm.rot * SOCKET;
    let mut scale = SIZE;
    let mut q = arm.rot;
    if k == Reel && working {
        carpentry::handle(
            g,
            &mut Joint {
                g: out,
                p: at,
                q,
                s: scale,
                flags: GHOST,
            },
        );
        return;
    }
    if k.solid() {
        // The bottom plane is supported by the glove, rather than driven
        // through a fist. Tilt toward the camera to reveal the top texture.
        at += arm.rot * vec3(-0.008, 0.051, -0.021);
        scale *= 0.946;
        q *= Quat::from_rotation_y(0.075);
    } else if cradle(k) {
        at += arm.rot * vec3(-0.017, 0.025, -0.024);
    }
    if working && let Some((cue, _, u)) = g.motion.cue {
        match cue {
            Gesture::Present | Gesture::Pour => {
                let passing = smooth((u - 0.2) / 0.28);
                let replenish = smooth((u - 0.74) / 0.26);
                scale *= 1. - 0.998 * passing * (1. - replenish);
                at.z -= 0.098 * passing * (1. - replenish);
                if scale < 0.012 {
                    return;
                }
            }
            Gesture::Eat => {
                let bite =
                    smooth((u - 0.26) / 0.1) + smooth((u - 0.46) / 0.1) + smooth((u - 0.66) / 0.1);
                scale *= 1. - bite * 0.192 * (1. - smooth((u - 0.78) / 0.22));
            }
            Gesture::Collect if k == Berry => {
                scale *= smooth((u - 0.35) / 0.14);
            }
            Gesture::Collect | Gesture::Reach => {}
        }
    }
    artifact(out, k, at, q, scale, GHOST);
}
/// Reach open, close around the three-fruit stem, turn it toward the light,
/// then stow it below the lens. This is a visual reward, never a second stack.
pub(super) fn pluck(out: &mut Geometry, g: &Game, aspect: f32, t: f32) {
    let reach = smooth(t / 0.34);
    let take = smooth((t - 0.31) / 0.16);
    let pull = smooth((t - 0.42) / 0.24);
    let stow = smooth((t - 0.65) / 0.31);
    let spread = aspect.clamp(1.05, 3.35);
    let pocket = vec3((0.22 * spread).clamp(0.29, 0.45), -0.62, -0.66);
    let grasp =
        Quat::from_rotation_y(0.27) * Quat::from_rotation_z(0.49) * Quat::from_rotation_x(-0.52);
    let rig = Rig {
        grip: pocket
            .lerp(vec3(0.154, -0.139, -0.911), reach)
            .lerp(vec3(0.243, -0.202, -0.702), pull)
            .lerp(pocket, stow),
        elbow: vec3(0.334 * spread, -0.465, -0.306)
            .lerp(vec3(0.412, -0.39, -0.375), reach * (1. - stow)),
        shoulder: vec3(0.315 * spread, -0.46, -0.078),
        rot: rest(Air).slerp(grasp, reach).slerp(rest(Berry), pull),
    };
    let v = out.vertices.len();
    let i = out.indices.len();
    sleeve(out, &rig, g, false);
    let mut hand = Joint {
        g: out,
        p: rig.grip,
        q: rig.rot,
        s: 0.91,
        flags: GHOST,
    };
    glove(&mut hand, Berry, 0.58 + 0.42 * take);
    if take > 0. {
        let stem = rig.grip + rig.rot * SOCKET;
        artifact(out, Berry, stem, rig.rot, SIZE * take, GHOST);
    }
    out.mirror_wrist(v, i);
    out.tuck_below(
        v,
        crate::render::rig_lens(aspect),
        1.30 * reach * (1. - stow) - 0.05,
    );
}

pub(super) fn cuff(m: &mut Joint<'_>, g: &Game, length: f32) {
    let d = length.min(0.48);
    // A stitched gusset under two crossed thread lines and a brass buckle.
    for j in 0..8 {
        let z = 0.136 + (d - 0.15).max(0.025) * j as f32 / 8.;
        m.part(vec3(-0.08, 0.048, z), vec3(0.004, 0.004, 0.009), 0x6a9190);
    }
    for j in 0..5 {
        let x = (j as f32 - 2.) * 0.018;
        m.part(vec3(x, 0.081, 0.135), vec3(0.008, 0.004, 0.004), 0x6a9190);
    }
    // A ship's compass set flush into the wrist. Its red half always
    // indicates geographical north, even while the dial pitches with a hit.
    let mut c = m.child(vec3(0., 0.084, 0.082), Quat::IDENTITY);
    c.part(Vec3::ZERO, vec3(0.064, 0.011, 0.064), 0x56352a);
    c.part(vec3(0., 0.007, 0.), vec3(0.058, 0.008, 0.058), 0xd39945);
    c.part(vec3(0., 0.012, 0.), vec3(0.048, 0.004, 0.048), 0x193e44);
    for j in 0..4 {
        let mut cut = c.child(
            Vec3::ZERO,
            Quat::from_rotation_y(j as f32 * std::f32::consts::FRAC_PI_2),
        );
        cut.part(vec3(0., 0.014, 0.02), vec3(0.003, 0.002, 0.006), 0xffda96);
    }
    let mut needle = c.child(vec3(0., 0.016, 0.), Quat::from_rotation_y(g.player.yaw));
    needle.part(vec3(0., 0., -0.009), vec3(0.006, 0.003, 0.017), 0xff6742);
    needle.part(vec3(0., 0., 0.009), vec3(0.006, 0.003, 0.017), 0xfff0cc);
    needle.part(Vec3::ZERO, vec3(0.007, 0.005, 0.007), 0xeeb452);
    for y in [-0.061, 0.061] {
        m.part(vec3(-0.086, y, 0.089), vec3(0.006, 0.009, 0.009), 0xf5c777);
    }
}

pub(super) fn detail(m: &mut Joint<'_>, k: Kind) {
    // Ash haft with a split pin, leather grip and contrasting inlaid spine.
    for sign in [-1., 1.] {
        m.part(
            vec3(0.051 * sign, 0.407, -0.009),
            vec3(0.006, 0.154, 0.027),
            0xab6637,
        );
        m.part(
            vec3(0.052 * sign, 0.351, 0.024),
            vec3(0.006, 0.061, 0.012),
            0x6a3322,
        );
        m.part(
            vec3(0.035 * sign, 0.379, 0.054),
            vec3(0.014, 0.181, 0.007),
            0xc68349,
        );
        m.part(
            vec3(0.069 * sign, 0.541, 0.01),
            vec3(0.014, 0.028, 0.029),
            0x67452b,
        );
    }
    m.part(vec3(0., 0.499, 0.), vec3(0.128, 0.019, 0.131), 0x3c4748);
    m.part(vec3(0., 0.568, 0.), vec3(0.131, 0.017, 0.142), 0xf6c776);
    m.part(vec3(0., -0.234, 0.), vec3(0.133, 0.018, 0.139), 0xe5a25c);
    m.part(vec3(0., -0.354, 0.), vec3(0.113, 0.035, 0.112), 0x906742);
    for sign in [-1., 1.] {
        match k {
            Pick => {
                // Bevels are separate faces: the flint edge catches light
                // only when the wrist actually turns under the sun.
                let pick = sign;
                let mut plane = m.child(
                    vec3(0., 0.63, pick * 0.3),
                    Quat::from_rotation_x(0.44 * pick),
                );
                plane.part(vec3(0., 0.049, 0.), vec3(0.115, 0.017, 0.197), 0x9dbeb6);
                plane.part(vec3(0., -0.048, 0.), vec3(0.117, 0.018, 0.202), 0x4c7174);
                m.part(
                    vec3(0., 0.742, 0.15 * sign),
                    vec3(0.137, 0.021, 0.133),
                    0x83a59f,
                );
                m.part(
                    vec3(0., 0.626, 0.15 * sign),
                    vec3(0.137, 0.024, 0.129),
                    0x2d474c,
                );
                m.part(
                    vec3(0., 0.674, 0.121 * sign),
                    vec3(0.143, 0.142, 0.024),
                    0xa1733e,
                );
                m.part(
                    vec3(0., 0.699, 0.091 * sign),
                    vec3(0.178, 0.176, 0.026),
                    0xf9bd62,
                );
                let mut pin = m.child(
                    vec3(sign * 0.082, 0.7, 0.),
                    Quat::from_rotation_x(std::f32::consts::FRAC_PI_4),
                );
                pin.part(Vec3::ZERO, vec3(0.017, 0.095, 0.095), 0x724733);
                pin.part(
                    vec3(sign * 0.009, 0., 0.),
                    vec3(0.011, 0.068, 0.068),
                    0x263e43,
                );
                pin.part(
                    vec3(sign * 0.017, 0., 0.),
                    vec3(0.009, 0.041, 0.041),
                    0x85e2bc,
                );
            }
            Ax => {
                m.part(
                    vec3(0.091 * sign, 0.681, -0.029),
                    vec3(0.018, 0.064, 0.074),
                    0xd08b41,
                );
                m.part(
                    vec3(0.099 * sign, 0.681, -0.029),
                    vec3(0.018, 0.028, 0.033),
                    0xf5c772,
                );
                m.part(
                    vec3(0.06 * sign, 0.531, -0.32),
                    vec3(0.012, 0.181, 0.022),
                    0xb3c4b8,
                );
                m.part(
                    vec3(0.06 * sign, 0.673, -0.249),
                    vec3(0.012, 0.024, 0.099),
                    0x678388,
                );
                m.part(
                    vec3(0.06 * sign, 0.706, -0.261),
                    vec3(0.012, 0.019, 0.075),
                    0xbdd2c6,
                );
                m.part(
                    vec3(0., 0.582 + 0.189 * sign, -0.379),
                    vec3(0.077, 0.043, 0.06),
                    0xf7eed4,
                );
            }
            Spade => {
                m.part(
                    vec3(0.046 * sign, 0.795, 0.),
                    vec3(0.019, 0.151, 0.069),
                    0x526e75,
                );
                m.part(
                    vec3(0.054 * sign, 0.776, 0.),
                    vec3(0.011, 0.026, 0.025),
                    0xd8994c,
                );
                m.part(
                    vec3(0., 0.795, sign * 0.164),
                    vec3(0.092, 0.32, 0.026),
                    0x556b6c,
                );
                m.part(
                    vec3(0., 0.642, sign * 0.125),
                    vec3(0.115, 0.032, 0.128),
                    0x393e3d,
                );
            }
            Reed => {
                m.part(
                    vec3(0., 0.712, sign * 0.154),
                    vec3(0.11, 0.035, 0.108),
                    0xfcdfa5,
                );
                m.part(
                    vec3(0., 1.092, sign * 0.155),
                    vec3(0.096, 0.041, 0.097),
                    0x8b5320,
                );
                m.part(
                    vec3(0., 1.122, sign * 0.155),
                    vec3(0.102, 0.013, 0.1),
                    0xffe3a8,
                );
            }
            _ => {}
        }
    }
}
