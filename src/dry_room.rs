//! Independent of the renderer's benchmarks. Identical little raised exhibition
//! on both revisions. Marker 16 crosses the middle of the central run of stone.
//! No time step or procedural staging moves the specimens between lighting cuts.
use crate::{
    catalogue::Kind::*,
    pack::Stack,
    proof::{memory, prewarm},
    render::{self, Renderer},
    sim::{Drop, Game},
    terrain::SEED,
};
use anyhow::Result;
use glam::{Vec3, ivec3, vec3};
use std::borrow::Cow;
use std::io::Write;
use std::path::PathBuf;

pub(super) fn surface(wgsl: &'static str) -> Cow<'static, str> {
    if std::env::var_os("CAIRNCURRENT_CROWN_MASK").is_some() {
        // Test-only classification. Keep wind, coverage, depth and the near
        // cutout. Red=leaf, green=near and blue=survey; water and sky=black.
        let mut study = wgsl.to_owned();
        for (src, dst) in [
            (
                "return vec4f(sky_colour(dir)+gallery_beam(dir,240.),1.);",
                "return vec4f(0.,0.,0.,1.);",
            ),
            (
                "return vec4f(fog(c,i.world),select(1.,.5,plant_class==32u));",
                "return vec4f(select(0.,1.,leaf),0.,1.,1.);",
            ),
            (
                "return vec4f(fog(lit,f.world),1.);",
                "return vec4f(select(0.,1.,(f.flags.y&16u)!=0u),1.,0.,1.);",
            ),
            (
                "return vec4f(fog(result,p),1.);",
                "return vec4f(0.,0.,0.,1.);",
            ),
            (
                "var c=reads(uv);",
                "var c=reads(uv); if g.viewport.x>0. {return vec4f(c,1.);}",
            ),
        ] {
            assert_eq!(study.matches(src).count(), 1);
            study = study.replace(src, dst);
        }
        return Cow::Owned(study);
    }
    if std::env::var_os("CAIRNCURRENT_ALBEDO").is_none() {
        return Cow::Borrowed(wgsl);
    }
    // Only the opt-in geometry study enables this. Preserve the exact mip,
    // nearest/linear filters, discard, UV, rig, camera, geometry and HUD.
    let old = "if t.a<.42 {discard;}";
    let view = "var c=reads(uv);";
    assert_eq!(wgsl.matches(old).count(), 1);
    assert_eq!(wgsl.matches(view).count(), 1);
    Cow::Owned(wgsl.replace(old,
        "if t.a<.42 {discard;}\n    if g.viewport.x>0. {return vec4f(select(t.rgb,f.color.rgb,f.flags.x==0u),0.);}")
            .replace(view,"var c=reads(uv);\n    if g.viewport.x>0. {return vec4f(c,1.);}"))
}
fn shelf() -> Game {
    let mut g = Game::new(SEED, false);
    g.intro = 0.;
    g.world.epoch = 207;
    g.arrivals = 0.;
    g.prefs.radius = 6;
    g.world.set_radius(6);
    g.prefs.quality = 2;
    g.prefs.fov = 52;
    g.map_off = true;
    g.fauna.clear();
    g.drops.clear();
    g.clock = 0.56;
    g.time = 0.32;
    // Slate extends continuously across 15/16, both vertically and as a cap.
    for x in -2..=33 {
        for z in 6..=21 {
            g.world.edit(ivec3(x, 36, z), Slate);
        }
        let material = [
            Basalt, Limestone, Vein, Slate, Slate, Cedar, Birch, Boards, Amber,
        ][(x - 12).rem_euclid(9) as usize];
        for y in 37..=39 {
            g.world.edit(ivec3(x, y, 6), material);
        }
        g.world.edit(ivec3(x, 37, 7), material);
    }
    for (i, k) in [
        Basalt, Limestone, Vein, Slate, Slate, Cedar, Birch, Boards, Amber,
    ]
    .into_iter()
    .enumerate()
    {
        g.pack.slots[i] = Stack::new(k, (i + 1) as u16);
        g.drops.push(Drop {
            pos: vec3(12.5 + i as f32, 38.39, 7.53),
            carry: Vec3::ZERO,
            vel: Vec3::ZERO,
            stack: Stack::new(k, 1),
            age: 0.1,
        });
    }
    g.pack.selected = 5;
    g.player.p = vec3(16., 37.001, 13.);
    g.world.stream(g.player.p);
    g.player.face(vec3(16., 38.5, 7.));
    g.aim();
    g
}
fn write_image(r: &Renderer, target: &wgpu::Texture, out: &std::path::Path) -> Result<()> {
    let [w, h] = r.native;
    render::png(out, w, h, &r.pixels(target)?)
}
#[test]
#[ignore = "offscreen artist's inspection room; synthetic specimens"]
fn grazing_display() -> Result<()> {
    let Some(destination) = std::env::var_os("CAIRNCURRENT_SAMPLES") else {
        return Ok(());
    };
    let dir = PathBuf::from(destination);
    std::fs::create_dir(&dir)?;
    let mut c = memory(1280, 720)?;
    c.g = shelf();
    prewarm(&mut c);
    let target = c.r.picture();
    let view = target.create_view(&Default::default());
    let mut poses = std::fs::File::create(dir.join("poses.tsv"))?;
    writeln!(poses, "frame\teye\ttarget\tclock\tclock_seconds\thud")?;
    for (name, feet, spot, clock, kit) in [
        (
            "counter",
            vec3(16.5, 37.001, 12.95),
            vec3(16.5, 38.49, 7.),
            0.56,
            true,
        ),
        (
            "night",
            vec3(16.5, 37.001, 12.95),
            vec3(16.5, 38.49, 7.),
            0.06,
            true,
        ),
        (
            "grain",
            vec3(17.82, 37.001, 9.52),
            vec3(17.82, 38.39, 7.2),
            0.56,
            true,
        ),
        (
            "stone",
            vec3(14.86, 37.001, 9.52),
            vec3(14.86, 38.39, 7.2),
            0.56,
            true,
        ),
        (
            "bank",
            vec3(16., 38.001, 10.15),
            vec3(16., 37.73, 7.86),
            0.39,
            false,
        ),
        (
            "graze",
            vec3(12., 37.001, 8.35),
            vec3(16., 38.43, 7.),
            0.56,
            false,
        ),
        (
            "distance",
            vec3(16., 37.001, 20.),
            vec3(16., 38.5, 7.),
            0.56,
            false,
        ),
        (
            "raking",
            vec3(12., 37.001, 8.35),
            vec3(16., 38.43, 7.),
            0.64,
            false,
        ),
        (
            "shelf",
            vec3(16.5, 37.001, 12.95),
            vec3(16.5, 38.49, 7.),
            0.56,
            false,
        ),
    ] {
        c.g.player.p = feet;
        c.g.player.face(spot);
        c.g.clock = clock;
        c.g.map_off = !kit;
        c.g.aim();
        writeln!(
            poses,
            "{name}\t{:?}\t{spot:?}\t{clock}\t{}\t{kit}",
            c.g.player.eye(),
            c.g.time
        )?;
        c.draw(&view);
        write_image(&c.r, &target, &dir.join(format!("{name}.png")))?;
    }
    let mut raw = if std::env::var_os("CAIRNCURRENT_SCAN").is_some() {
        Some(std::io::BufWriter::new(std::fs::File::create_new(
            dir.join("pass.rgba"),
        )?))
    } else {
        None
    };
    // A one-way parallel dolly, 3.75 m/s, 120 frames at 30 Hz.
    for n in 0..120 {
        let t = n as f32 / 30.;
        let u = n as f32 / 119.;
        let at = vec3(7.5 + 15. * u, 37.001, 8.81);
        let spot = at + vec3(3.21, 1.34, -1.81);
        c.g.player.p = at;
        c.g.player.face(spot);
        c.g.clock = 0.56;
        c.g.time = 0.32 + t;
        c.g.aim();
        writeln!(
            poses,
            "{n}\t{:?}\t{spot:?}\t{}\t{}\tfalse",
            c.g.player.eye(),
            c.g.clock,
            c.g.time
        )?;
        c.draw(&view);
        let rgba = c.r.pixels(&target)?;
        if let Some(stream) = raw.as_mut() {
            stream.write_all(&rgba)?;
        }
        if n % 12 == 0 || n == 119 {
            render::png(&dir.join(format!("dolly-{n:03}.png")), 1280, 720, &rgba)?;
        }
    }
    if let Some(stream) = raw.as_mut() {
        stream.flush()?
    }
    // A view per belt slot. Keep each hand, parcel and wall sample in one
    // picture at fixed range; do not infer every held orientation from one
    // example. These are specimen poses, not inventory-input footage.
    let pairs = dir.join("grips");
    std::fs::create_dir(&pairs)?;
    let mut keys = std::fs::File::create_new(pairs.join("keys.tsv"))?;
    writeln!(keys, "slot\tmaterial\teye\tobject")?;
    c.g.map_off = false;
    c.g.time = 0.32;
    c.g.clock = 0.56;
    for i in 0..9 {
        let drop = c.g.drops[i].pos;
        let material = c.g.pack.slots[i].kind;
        assert_eq!(material, c.g.drops[i].stack.kind);
        c.g.pack.selected = i;
        c.g.player.p = vec3(drop.x, 37.41, 9.79);
        let spot = vec3(drop.x + 0.22, 38.39, 7.15);
        c.g.player.face(spot);
        c.g.aim();
        writeln!(
            keys,
            "{}\t{material:?}\t{:?}\t{drop:?}",
            i + 1,
            c.g.player.eye()
        )?;
        c.draw(&view);
        write_image(&c.r, &target, &pairs.join(format!("grip-{:02}.png", i + 1)))?;
    }
    Ok(())
}
