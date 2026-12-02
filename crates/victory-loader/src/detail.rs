//! The title's level of detail, overridden at load (`VICTORY_LOD_SCALE`,
//! `VICTORY_SMALL_CULL`, `VICTORY_VEHICLE_LOD_BIAS`; each off without it):
//! fewer and cheaper draws for the submitting thread.
//!
//! The title keeps these in its own settings (`settings.xml` in its
//! storage, `advancedGraphics`: `lodScale`, `smallCullThreshold`,
//! `vehicleLodBias`), so the same values can be put there with no code at
//! all, the title closed. These switches do it without touching the
//! title's files, for launch scripts and A/B runs.
//!
//! `CSettingsManager::ApplySettings` (+0x22434a0, the function
//! `VICTORY_PATCH_RESOLUTION` changes the output size in) copies each value
//! from the live settings into the global the engine reads. Three of those
//! copies are made to store the value asked for instead: the reader of
//! `lodScale` also feeds the call after it (+0x5edebc0), which turns the
//! scale into a distance, so that one is handed the value in `xmm0` as well.
//! Each place is BLAKE3-compared with the build's bytes first (only the
//! hashes are kept here, `docs/asset-policy.md`) and left alone, said so, if
//! it differs.
//!
//! The places and the globals are ToLIManl/VIctory-Hydra's (ecbd78be7,
//! "Stage 14"); the code here is ours, in the form `crate::frame_rate` reads
//! its own places in. What they measured there (RTX 3060, Ryzen 5 5600X,
//! 1080p at 0.667 scale; self-reported, one PC, with other changes in the
//! same step): world draws 4,069 -> 2,674 a frame at 0.35 / 2.5 / 0.5, and
//! 2,369 with 0.25 / 3.5 / 1.5 and lower shadows; the median 17.4 -> 21.7
//! fps. VIctory-NVIDIA#446 measured the settings-file route (RTX 3060,
//! `lodScale` 1.0 -> 0.6 and `grassLod` 0.8 -> 0.4 with three effects off):
//! 5,945 draws / 172 ms -> 4,212 / 125 ms at one spot.
//!
//! The title does not leave the scale where it was put: its LOD start-up
//! (+0x1df5040) stores 1.0 into the global some 40 s into a run (seen once),
//! while the distance already made of it stays. So [`apply_asked`] keeps the
//! globals at what was asked for, for the rest of the run ([`hold`]).
//!
//! What the picture loses: `lodScale` sets the distance detailed models are
//! drawn to, `clamp(scale, 0, 1) * 950 + 50` metres (the settings file holds
//! 1.0, 1,000 m; 0.35 is 382 m), so lower-detail models and their pop come
//! nearer. `smallCullThreshold` (1.0 as the title ships) culls small objects
//! sooner the higher it is. `vehicleLodBias` (0.0) picks lower models for
//! distant vehicles the higher it is.

use crate::frame_rate::Patched;

/// A place in the title's code to change: its offset in the image, what it
/// is, and the length and BLAKE3 hash (hex) of the bytes there, compared
/// first. The bytes themselves are not kept (`docs/asset-policy.md`).
#[derive(Clone, Copy)]
pub struct Place {
    pub at: usize,
    pub what: &'static str,
    pub len: usize,
    pub hash: &'static str,
}

/// The global the engine reads the world LOD scale from; written by
/// [`LOD_SCALE`], then turned into a distance (`clamp(s, 0, 1) * 950 + 50`
/// into +0x6b520b0) by the call that follows it (+0x5edebc0), from `xmm0`.
pub const LOD_SCALE_GLOBAL: usize = 0xa15e200;
/// The distance detailed models reach, in metres, made of the scale.
pub const LOD_METRES_GLOBAL: usize = 0x6b520b0;
/// The small-object cull threshold's global ([`SMALL_CULL`]).
pub const SMALL_CULL_GLOBAL: usize = 0x684984c;
/// The vehicle LOD bias's global, stored by its setter +0x5eef340 (`vmovss
/// [+0x8fe0850], xmm0; ret`), which [`VEHICLE_LOD_BIAS`] replaces.
pub const VEHICLE_LOD_BIAS_GLOBAL: usize = 0x8fe0850;

/// +0x224360a: the settings' `lodScale` loaded into `xmm0` out of the
/// settings object (`+0xd4`) and stored to [`LOD_SCALE_GLOBAL`].
pub const LOD_SCALE: Place = Place {
    at: 0x224360a,
    what: "world LOD scale",
    len: 16,
    hash: "c2ece5fdb8bc433a1b08c9d087d91c06f4ec1e5b3ea6e19f43d507306538acbb",
};

/// +0x2243651: `smallCullThreshold` (`+0x10c` of the settings object) stored
/// to [`SMALL_CULL_GLOBAL`].
pub const SMALL_CULL: Place = Place {
    at: 0x2243651,
    what: "small-object cull threshold",
    len: 16,
    hash: "55595c4229f8f21a8feea4eb653b05d088e3fd84711c6df4f54bada883b05871",
};

/// +0x2243720: `vehicleLodBias` (`+0x184`) loaded into `xmm0` and handed to
/// its setter (+0x5eef340), which stores it.
pub const VEHICLE_LOD_BIAS: Place = Place {
    at: 0x2243720,
    what: "vehicle LOD bias",
    len: 13,
    hash: "1e2d98e1dfae6dbd60a9855c513e995ce4f72d756ae5d824c4dc31b744996a8c",
};

/// The three places together, for a caller that reports them.
pub const PLACES: [Place; 3] = [LOD_SCALE, SMALL_CULL, VEHICLE_LOD_BIAS];

/// `rel32` from the end of an instruction at image offset `next` to `to`.
fn rel(to: usize, next: usize) -> [u8; 4] {
    ((to as i64 - next as i64) as i32).to_le_bytes()
}

/// What goes at [`LOD_SCALE`] (16 bytes): `mov eax, scale ; mov
/// [+0xa15e200], eax ; vmovd xmm0, eax ; nop`, so the call after it is
/// handed the same value in `xmm0`.
pub fn lod_scale_code(scale: f32) -> Vec<u8> {
    let mut c = vec![0xb8];
    c.extend(scale.to_bits().to_le_bytes());
    c.extend([0x89, 0x05]);
    c.extend(rel(LOD_SCALE_GLOBAL, LOD_SCALE.at + c.len() + 4));
    c.extend([0xc5, 0xf9, 0x6e, 0xc0, 0x90]);
    c
}

/// `mov dword [rip+d], value` storing `value` to `global` from an instruction
/// at `at`, padded with `nop` to `len` bytes.
fn store_code(at: usize, global: usize, value: f32, len: usize) -> Vec<u8> {
    let mut c = vec![0xc7, 0x05];
    // The displacement counts from the end of the instruction, past its four
    // bytes of value.
    c.extend(rel(global, at + c.len() + 8));
    c.extend(value.to_bits().to_le_bytes());
    c.resize(len, 0x90);
    c
}

/// What goes at [`SMALL_CULL`] (16 bytes): the threshold stored to its
/// global.
pub fn small_cull_code(threshold: f32) -> Vec<u8> {
    store_code(SMALL_CULL.at, SMALL_CULL_GLOBAL, threshold, SMALL_CULL.len)
}

/// What goes at [`VEHICLE_LOD_BIAS`] (13 bytes): the bias stored to the
/// global its setter writes, the setter not called.
pub fn vehicle_lod_bias_code(bias: f32) -> Vec<u8> {
    store_code(
        VEHICLE_LOD_BIAS.at,
        VEHICLE_LOD_BIAS_GLOBAL,
        bias,
        VEHICLE_LOD_BIAS.len,
    )
}

/// A number in `range`; unset, empty, `0` or `off` is `None` (the title's
/// own value), as is anything else (said why).
fn asked(var: &str, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    let spec = std::env::var(var).ok()?;
    let value = parse(&spec, range.clone());
    if value.is_none() && !is_off(&spec) {
        eprintln!(
            "VIctory: {var}={spec}: expected {} to {}, or 0/off for the title's own",
            range.start(),
            range.end()
        );
    }
    value
}

fn is_off(spec: &str) -> bool {
    let s = spec.trim();
    s.is_empty() || s == "0" || s.eq_ignore_ascii_case("off")
}

pub fn parse(spec: &str, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    if is_off(spec) {
        return None;
    }
    spec.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v != 0.0 && range.contains(v))
}

/// `VICTORY_LOD_SCALE=<s>`, 0.05 to 1.0 (Hydra's preset: 0.35, then 0.25).
pub fn asked_lod_scale() -> Option<f32> {
    asked("VICTORY_LOD_SCALE", 0.05..=1.0)
}

/// `VICTORY_SMALL_CULL=<t>`, 0.25 to 16 (the title's own 1.0; Hydra's
/// preset: 2.5, then 3.5).
pub fn asked_small_cull() -> Option<f32> {
    asked("VICTORY_SMALL_CULL", 0.25..=16.0)
}

/// `VICTORY_VEHICLE_LOD_BIAS=<b>`, -2 to 4 (the title's own 0.0; Hydra's
/// preset: 0.5, then 1.5).
pub fn asked_vehicle_lod_bias() -> Option<f32> {
    asked("VICTORY_VEHICLE_LOD_BIAS", -2.0..=4.0)
}

/// Keeps `held` (a global by its offset, and the value it should hold) at
/// those values: looked at twice a second, put back if the title stored
/// another, and said the first times.
#[cfg(windows)]
fn hold(base: usize, held: Vec<(usize, f32)>) {
    let spawned = std::thread::Builder::new()
        .name("victory-lod".into())
        .spawn(move || {
            let mut said = 0;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                for &(offset, value) in &held {
                    let at = (base + offset) as *mut u32;
                    // SAFETY: an aligned global in the data of the title's
                    // image, which stays mapped; the title reads and writes
                    // it with plain 32-bit loads and stores as well.
                    let was = f32::from_bits(unsafe { at.read_volatile() });
                    if was == value {
                        continue;
                    }
                    // SAFETY: as above.
                    unsafe { at.write_volatile(value.to_bits()) };
                    if said < 16 {
                        said += 1;
                        tracing::info!(
                            global = format_args!("{offset:#x}"),
                            was,
                            now = value,
                            "detail: put back to what was asked"
                        );
                    }
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "detail: no thread to keep the values asked for");
    }
}

/// What a switch asks: the place, its code, its value for the log, and the
/// globals kept at their values.
#[cfg(windows)]
type Asked = (&'static Place, Vec<u8>, String, Vec<(usize, f32)>);

/// Applies what the switches ask for, and keeps it so ([`hold`]); a line
/// each in the log and on standard output.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread runs its
/// code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) {
    let mut asked: Vec<Asked> = Vec::new();
    if let Some(s) = asked_lod_scale() {
        let metres = s.clamp(0.0, 1.0) * 950.0 + 50.0;
        asked.push((
            &LOD_SCALE,
            lod_scale_code(s),
            format!("{s} ({metres:.0} m)"),
            vec![(LOD_SCALE_GLOBAL, s), (LOD_METRES_GLOBAL, metres)],
        ));
    }
    if let Some(t) = asked_small_cull() {
        asked.push((
            &SMALL_CULL,
            small_cull_code(t),
            format!("{t}"),
            vec![(SMALL_CULL_GLOBAL, t)],
        ));
    }
    if let Some(b) = asked_vehicle_lod_bias() {
        asked.push((
            &VEHICLE_LOD_BIAS,
            vehicle_lod_bias_code(b),
            format!("{b}"),
            vec![(VEHICLE_LOD_BIAS_GLOBAL, b)],
        ));
    }
    let mut held = Vec::new();
    for (place, code, value, globals) in asked {
        // SAFETY: the caller's promise.
        let done = unsafe { crate::frame_rate::change(base, size, place.at, place.len, place.hash, &code) };
        let offset = format!("{:#x}", place.at);
        match done {
            Patched::Done => {
                tracing::info!(site = %offset, what = place.what, value, "detail: patched")
            }
            Patched::Differs => {
                tracing::warn!(site = %offset, what = place.what, "detail: not patched, the title's bytes there are not the ones expected (another build?)")
            }
            Patched::Failed(why) => {
                tracing::warn!(site = %offset, what = place.what, why, "detail: not patched")
            }
            Patched::Withheld => {
                tracing::warn!(site = %offset, what = place.what, "detail: not patched (withheld)")
            }
        }
        println!(
            "detail: {} ({value}) at title+{offset}: {done:?}",
            place.what
        );
        // Only in the build whose code writes these globals.
        if done == Patched::Done {
            held.extend(globals);
        }
    }
    if !held.is_empty() {
        hold(base, held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the `rel32` ending at `end` of `code` placed at `at` points.
    fn target(at: usize, code: &[u8], end: usize) -> usize {
        (at as i64
            + end as i64
            + i64::from(i32::from_le_bytes(code[end - 4..end].try_into().unwrap())))
            as usize
    }

    #[test]
    fn the_places_are_where_the_settings_are_applied() {
        // ApplySettings begins at +0x22434a0; the LOD copies are in it.
        for place in PLACES {
            assert!(place.at > 0x22434a0, "{:#x}", place.at);
            assert!(place.at + place.len <= 0x2243a00, "{:#x}", place.at);
            assert_eq!(place.hash.len(), 64, "{}", place.what);
            assert!(place.hash.bytes().all(|b| b.is_ascii_hexdigit()));
        }
        // The three are distinct places, in the order the title reads them.
        const { assert!(LOD_SCALE.at < SMALL_CULL.at && SMALL_CULL.at < VEHICLE_LOD_BIAS.at) };
        // The globals are distinct and inside the image the title maps.
        let globals = [
            LOD_SCALE_GLOBAL,
            LOD_METRES_GLOBAL,
            SMALL_CULL_GLOBAL,
            VEHICLE_LOD_BIAS_GLOBAL,
        ];
        for (i, a) in globals.iter().enumerate() {
            for b in &globals[i + 1..] {
                assert_ne!(a, b);
            }
            assert!(*a > 0x6800000 && *a < 0xb000000, "{a:#x}");
        }
    }

    #[test]
    fn the_codes_store_the_value_where_the_title_did() {
        let lod = lod_scale_code(0.35);
        assert_eq!(lod.len(), LOD_SCALE.len);
        assert_eq!(lod[0], 0xb8, "mov eax, imm32");
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(lod[1..5].try_into().unwrap())),
            0.35
        );
        assert_eq!(lod[5..7], [0x89, 0x05], "mov [rip+d], eax");
        assert_eq!(
            target(LOD_SCALE.at, &lod, 11),
            LOD_SCALE_GLOBAL,
            "the store lands on the scale the engine reads"
        );
        assert_eq!(lod[11..], [0xc5, 0xf9, 0x6e, 0xc0, 0x90], "vmovd xmm0, eax ; nop");

        for (place, global, code) in [
            (&SMALL_CULL, SMALL_CULL_GLOBAL, small_cull_code(2.5)),
            (
                &VEHICLE_LOD_BIAS,
                VEHICLE_LOD_BIAS_GLOBAL,
                vehicle_lod_bias_code(-0.5),
            ),
        ] {
            assert_eq!(code.len(), place.len);
            assert_eq!(code[..2], [0xc7, 0x05], "mov dword [rip+d], imm32");
            // The displacement counts from the end of the 10-byte instruction.
            let disp = i32::from_le_bytes(code[2..6].try_into().unwrap());
            assert_eq!((place.at as i64 + 10 + i64::from(disp)) as usize, global);
            assert!(code[10..].iter().all(|&b| b == 0x90), "padded with nops");
        }
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(small_cull_code(2.5)[6..10].try_into().unwrap())),
            2.5
        );
        assert_eq!(
            f32::from_bits(u32::from_le_bytes(
                vehicle_lod_bias_code(-0.5)[6..10].try_into().unwrap()
            )),
            -0.5
        );
        // A scale of 1.0 is the title's own: the distance it makes stays 1,000 m.
        let metres = |s: f32| s.clamp(0.0, 1.0) * 950.0 + 50.0;
        assert_eq!(metres(1.0), 1000.0);
        assert_eq!(metres(0.35), 382.5);
    }

    #[test]
    fn switches_parse() {
        assert_eq!(parse("0.35", 0.05..=1.0), Some(0.35));
        assert_eq!(parse(" 1 ", 0.05..=1.0), Some(1.0));
        assert_eq!(parse("0", 0.05..=1.0), None);
        assert_eq!(parse("off", 0.05..=1.0), None);
        assert_eq!(parse("OFF", 0.05..=1.0), None);
        assert_eq!(parse("", 0.05..=1.0), None);
        assert_eq!(parse("1.5", 0.05..=1.0), None);
        assert_eq!(parse("0.01", 0.05..=1.0), None);
        assert_eq!(parse("nan", 0.05..=1.0), None);
        assert_eq!(parse("inf", 0.05..=1.0), None);
        assert_eq!(parse("fast", 0.05..=1.0), None);
        assert_eq!(parse("-0.5", -2.0..=4.0), Some(-0.5));
        assert_eq!(parse("3.5", 0.25..=16.0), Some(3.5));
        assert_eq!(parse("2.5", 0.25..=16.0), Some(2.5));
        assert_eq!(parse("0.2", 0.25..=16.0), None);
    }
}
