//! Direct readback of source texels for review. Each pair is a face followed
//! by a cap, in catalogue order. No renderer, lighting, filtering or retouch.
use super::*;
use std::collections::BTreeSet;

#[test]
fn every_varying_lid_has_a_dedicated_nonwrapping_plate() {
    let mut layers = BTreeSet::new();
    for &k in ALL {
        assert!(layers.insert(tile(k, false)));
    }
    for &k in ALL {
        if has_lid(k) {
            assert!(layers.insert(tile(k, true)));
        } else {
            assert_eq!(tile(k, true), tile(k, false));
            for i in 0..1024 {
                assert_eq!(
                    pixel(k, false, i % 32, i / 32),
                    pixel(k, true, i % 32, i / 32),
                    "{k:?}"
                );
            }
        }
    }
    assert_eq!(layers.len(), BASE_LAYERS);
    assert_eq!(*layers.last().unwrap() as usize, BASE_LAYERS - 1);
}

#[test]
fn no_two_playable_blocks_share_both_cuts() {
    let mut plates = BTreeSet::new();
    for &k in ALL
        .iter()
        .filter(|k| k.solid() || k.placeable() || **k == Tide)
    {
        let mut duo = Vec::new();
        for top in [false, true] {
            let plate: Vec<_> = (0..1024).map(|p| pixel(k, top, p % 32, p / 32)).collect();
            let solid = plate.iter().filter(|p| p[3] > 127).count();
            if k.sprig() {
                assert!((120..850).contains(&solid), "{k:?}: {solid}");
            } else if k.canopy() && k != Cap {
                assert!((730..990).contains(&solid), "{k:?}: {solid}");
            } else {
                assert_eq!(solid, 1024, "{k:?}");
            }
            duo.extend(plate);
        }
        assert!(plates.insert(duo), "duplicate at {k:?}");
    }
    assert!(plates.len() >= 95);
}
#[test]
fn cuts_keep_their_ink_identity_across_column_and_patch_boundaries() {
    use glam::ivec3;
    let mut present = BTreeSet::new();
    for &(k, top) in SUPPLEMENTS {
        let n = TWINS[tile(k, top) as usize];
        assert!((BASE_LAYERS..LAYERS as usize).contains(&(n as usize)) && present.insert(n));
        let dif = (0..1024)
            .filter(|p| pixel(k, top, p % 32, p / 32) != inks::carve(k, top, p % 32, p / 32, true))
            .count();
        assert!(dif > 85, "{k:?} alternate changed only {dif} texels");
        let choices = (-40..=40)
            .map(|x| facet(k, top, ivec3(x, 11, -16), 9))
            .collect::<BTreeSet<_>>();
        let mut expected = BTreeSet::from([n, tile(k, top)]);
        if let Some(i) = QUARTETS.iter().position(|v| *v == k) {
            expected.extend([(MORE + 2 * i) as u8, (MORE + 2 * i + 1) as u8]);
        }
        assert_eq!(choices, expected);
    }
    for z in [-9_981_339, -17, -1, 0, 15, 16, 6_183_999] {
        let mut last: Option<[u8; 3]> = None;
        for x in -72..=72 {
            let colour = Wash::column(x, z, 388).colour(Leaves, false);
            if let Some([a, b, c]) = last {
                assert!(
                    colour[0].abs_diff(a) <= 10
                        && colour[1].abs_diff(b) <= 10
                        && colour[2].abs_diff(c) <= 10,
                    "{x} / {z}"
                );
            }
            last = Some(colour);
        }
    }
}

#[test]
fn quartets_share_a_rim_not_a_repeating_interior() {
    use glam::{IVec3, ivec3};
    for k in QUARTETS {
        let pixel = |u: i32, v: i32, plate: usize| inks::shelf(k, u, v, plate);
        for i in 0..4 {
            for u in 0..16 {
                assert_eq!(pixel(u, 0, 0), pixel(u, 15, i));
                assert_eq!(pixel(u, 15, 0), pixel(u, 0, i));
                assert_eq!(pixel(0, u, 0), pixel(15, u, i));
                assert_eq!(pixel(15, u, 0), pixel(0, u, i));
            }
            for j in 0..i {
                assert!(
                    (0..256)
                        .filter(|n| pixel(n % 16, n / 16, j) != pixel(n % 16, n / 16, i))
                        .count()
                        > 46
                );
            }
        }
        for x in -72..=72 {
            let at = ivec3(x, 16, -16);
            for lid in [false, true] {
                for delta in [IVec3::X, IVec3::Y, IVec3::Z] {
                    assert_ne!(facet(k, lid, at, 64010), facet(k, lid, at + delta, 64010));
                }
            }
        }
    }
}
#[test]
#[ignore = "writes a catalogue of side/cap pairs for an art audit"]
fn material_proof() {
    let Some(output) = std::env::var_os("CAIRNCURRENT_SAMPLES") else {
        return;
    };
    let root = std::path::PathBuf::from(output);
    std::fs::create_dir(&root).unwrap();
    let chosen = ALL
        .iter()
        .copied()
        .filter(|k| k.solid() || k.placeable() || *k == Tide)
        .collect::<Vec<_>>();
    let (cols, scale) = (8, 2);
    let stride = cols * (2 * 32 * scale + 8);
    let rows = chosen.len().div_ceil(cols);
    let height = rows * (32 * scale + 8);
    let mut sheet = [24u8, 31, 43, 255].repeat(height * stride);
    let mut swatches = Vec::new();
    let mut report =
        String::from("index\tmaterial\tname\tclass\tface\tprinted\tcolours\tluma_min\tluma_max\n");
    for (i, k) in chosen.iter().copied().enumerate() {
        for top in [false, true] {
            let mut used = BTreeSet::new();
            let mut lit = (255, 0, 0);
            for y in 0..32 {
                for x in 0..32 {
                    let p = pixel(k, top, x, y);
                    swatches.extend_from_slice(&p);
                    if p[3] < 100 {
                        continue;
                    }
                    used.insert(p);
                    let light =
                        (u32::from(p[0]) * 27 + u32::from(p[1]) * 66 + u32::from(p[2]) * 7) / 100;
                    lit.0 = lit.0.min(light);
                    lit.1 = lit.1.max(light);
                    lit.2 += 1;
                    let u = 4
                        + (i % cols) * (scale * 64 + 8)
                        + (x as usize + 32 * usize::from(top)) * scale;
                    let v = 4 + (i / cols) * (scale * 32 + 8) + y as usize * scale;
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let off = ((v + dy) * stride + u + dx) * 4;
                            sheet[off..off + 4].copy_from_slice(&p);
                        }
                    }
                }
            }
            report.push_str(&format!(
                "{i}\t{k:?}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\n",
                k.name(),
                k.class(),
                if top { "cap" } else { "face" },
                lit.2,
                used.len(),
                lit.0,
                lit.1
            ));
        }
    }
    crate::render::png(
        &root.join("sheet.png"),
        stride as u32,
        height as u32,
        &sheet,
    )
    .unwrap();
    std::fs::write(root.join("catalogue.tsv"), report).unwrap();
    std::fs::write(root.join("texels.bin"), swatches).unwrap();
    eprintln!("{} voxel types, paired side and cap", chosen.len());
}
