//! Everything specific to the title: its container formats, build
//! identities, and the hooks we place in its code (located by per-build
//! offsets or byte-pattern signatures). What may and may not be stored here
//! is defined in docs/asset-policy.md.

pub mod prompts;
pub mod sgd5;

/// A specific build of the title executable we know how to run.
#[derive(Debug, Clone, Copy)]
pub struct KnownBuild {
    /// Our own label, e.g. "1.0.0 retail".
    pub label: &'static str,
    /// BLAKE3 of the original executable, hex.
    pub blake3: &'static str,
    /// Changes to its code made before it is mapped.
    pub patches: &'static [CodePatch],
    /// The RPF9 archive the title opens first during its start, beside the executable.
    pub startup_archive: &'static str,
    /// The archives beside the executable, by name.
    pub archives: &'static [&'static str],
    /// Files of the package the title cannot start without, checked before
    /// it runs.
    pub required_files: &'static [RequiredFile],
    /// Checked offsets for the keyboard prompt hook.
    pub key_prompts: prompts::HookOffsets,
    /// Where the transient table fills and the persistent table objects
    /// are, for the descriptor-table detours (`victory_gpu::tablefill`).
    /// None when the build's tables stay undescribed.
    pub descriptor_tables: Option<DescriptorTables>,
}

/// A file of the package that the build needs, relative to its folder
/// (`/`-separated), with its size in a copy that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredFile {
    pub path: &'static str,
    pub size: u64,
    /// What the title does without it, as told to the player.
    pub without: &'static str,
}

/// A change to title code: at `rva`, the bytes `expect` (a short signature
/// checked before anything is written) become `write`, our own code.
#[derive(Debug, Clone, Copy)]
pub struct CodePatch {
    /// Our name for it, as logged.
    pub name: &'static str,
    pub rva: u32,
    pub expect: &'static [u8],
    pub write: &'static [u8],
}

/// A title function to detour.
#[derive(Debug, Clone, Copy)]
pub struct Function {
    /// Its offset in the image.
    pub rva: usize,
    /// Its first whole instructions, five bytes or more: what the detour's
    /// jump displaces. None is a relative branch or a branch's target.
    pub entry: &'static [u8],
    /// Offsets in `entry` of the 32-bit displacements of RIP-relative
    /// operands.
    pub rip_relative: &'static [usize],
}

/// What describes the title's descriptor tables to the layer
/// (`victory_gpu` `tablefill`).
/// A transient table is filled whole by one of two functions and
/// bound right after, in the same call on the same thread; the persistent
/// tables of the global blocks are objects made once at the title's init.
#[derive(Debug, Clone, Copy)]
pub struct DescriptorTables {
    /// `descriptor_table_fill(binding block, layout, table)` (graphics, and
    /// dispatches on a graphics context) and
    /// `cctx_descriptor_table_fill_impl` (async compute), the same
    /// arguments; neither returns a value. Each is reached only through the
    /// jump of its thunk, and writes every entry the layout names into the
    /// table, which nothing writes after.
    pub fills: [Function; 2],
    /// Offset in the image of `g_desc_global_tables`, `count` pointers to
    /// the table objects (null until the title's init makes them, and for
    /// a block whose hash has no layout); of the byte
    /// `desc_global_tables_create_q` sets when it has made them all; in an
    /// object, the layout pointer (its low two bits the root table index)
    /// and the table's address.
    pub objects: usize,
    pub count: usize,
    pub made: usize,
    pub layout_at: usize,
    pub table_at: usize,
}

/// `mov eax, 6; ret`: the upscaler a Series X uses.
const UPSCALER_6: &[u8] = &[0xb8, 0x06, 0x00, 0x00, 0x00, 0xc3];

/// Builds we support.
pub const KNOWN_BUILDS: &[KnownBuild] = &[KnownBuild {
    label: "Xbox Series master",
    blake3: "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
    // The title picks its upscaler by console: on a Series S with the
    // FidelityFX upscaler's capability, FSR 4 (type 7), else its own
    // (type 6, as on a Series X). Both functions that make the choice
    // return 6, so a Series S runs its own render profile with its own
    // upscaler. (From fxceless/victory-fork#798, where FSR 4's frames were
    // black with `--console series-s`.) On this tree FSR 4 runs, through
    // the translator, and costs: in the prologue's cell (RTX 3090 Ti,
    // 4,300 to 4,700 draws a frame) a median of 28.5 frames a second with
    // it against 30.9 without, 88 against 38 MB a frame of title memory
    // copied for the card and 21.6 against 0.8 MB a frame copied back.
    // Not applied when the title's FidelityFX path is asked for (DLSS,
    // frame generation, `VICTORY_FSR_PATH`: `victory run` says so).
    patches: &[
        CodePatch {
            name: "upscaler choice",
            rva: 0x7e_93f0,
            expect: &[0x48, 0x83, 0xec, 0x28, 0x80, 0x3d],
            write: UPSCALER_6,
        },
        CodePatch {
            name: "upscaler choice (the per-frame copy)",
            rva: 0x540_0190,
            expect: &[0x48, 0x83, 0xec, 0x28, 0x48, 0x8b],
            write: UPSCALER_6,
        },
    ],
    startup_archive: "appdata0.rpf",
    archives: &[
        "anim.rpf",
        "appdata0.rpf",
        "audio.rpf",
        "common.rpf",
        "data.rpf",
        "levels.rpf",
        "movies.rpf",
        "navmeshes.rpf",
        "packs.rpf",
        "script.rpf",
        "shaders.rpf",
        "textures.rpf",
    ],
    // A key the title looks up while loading is registered only from this
    // texture database. A package without it (a `data/ttdb` of another
    // packaging: `ttdb_peds.ttpf`, `ttdb_props.ttpf`, `textures_loose.ttpf`
    // and no `graphics` folder) never opens it, and the title stops at its
    // own breakpoint, +0x3e42541, with nothing saying why (#421, #595,
    // #1622).
    required_files: &[RequiredFile {
        path: "data/ttdb/graphics/ttdb_graphics.ttpf",
        size: 34_411_776,
        without: "the title stops while loading, at its own breakpoint +0x3e42541 (#421)",
    }],
    key_prompts: prompts::HookOffsets {
        movie_address_builder: prompts::PointerOffset(0x62f_3388),
        string_assign: prompts::CodeOffset(0xeb_ba60),
    },
    descriptor_tables: Some(DescriptorTables {
        // Each begins with eight pushes and the frame's allocation; the
        // first four pushes (r15, r14, r13, r12) are displaced.
        fills: [
            Function { rva: 0x4D9_EFD0, entry: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54], rip_relative: &[] },
            Function { rva: 0x4EE_C8E0, entry: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54], rip_relative: &[] },
        ],
        objects: 0x765_0D90,
        count: 124,
        made: 0x765_118C,
        layout_at: 8,
        table_at: 0x10,
    }),
}];

/// What is wrong with a package's required files: those not there, and
/// those of another size than in a copy that runs (`(path, size)`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PackageCheck {
    pub missing: Vec<&'static RequiredFile>,
    pub other_size: Vec<(&'static RequiredFile, u64)>,
}

/// Checks the build's required files in the package folder `dir`.
pub fn check_package(build: &'static KnownBuild, dir: &std::path::Path) -> PackageCheck {
    let mut check = PackageCheck::default();
    for file in build.required_files {
        let path = file
            .path
            .split('/')
            .fold(dir.to_path_buf(), |p, part| p.join(part));
        match std::fs::metadata(&path) {
            Ok(m) if m.is_file() && m.len() == file.size => {}
            Ok(m) if m.is_file() => check.other_size.push((file, m.len())),
            _ => check.missing.push(file),
        }
    }
    check
}

/// Looks up a build by the BLAKE3 hash of its executable.
pub fn identify(blake3_hex: &str) -> Option<&'static KnownBuild> {
    KNOWN_BUILDS
        .iter()
        .find(|b| b.blake3.eq_ignore_ascii_case(blake3_hex))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_builds_are_well_formed() {
        for build in KNOWN_BUILDS {
            assert_eq!(build.blake3.len(), 64);
            assert!(build.blake3.bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(
                identify(&build.blake3.to_uppercase()).map(|b| b.label),
                Some(build.label)
            );
            for patch in build.patches {
                assert!(!patch.write.is_empty(), "{}", patch.name);
                assert_eq!(patch.expect.len(), patch.write.len(), "{}", patch.name);
            }
        }
        assert!(identify("00").is_none());
    }

    #[test]
    fn required_files_are_relative_and_sized() {
        for build in KNOWN_BUILDS {
            for file in build.required_files {
                assert!(
                    !file.path.starts_with('/')
                        && !file.path.contains('\\')
                        && !file.path.contains(".."),
                    "{}",
                    file.path
                );
                assert!(file.size > 0 && !file.without.is_empty(), "{}", file.path);
            }
        }
    }

    /// A package folder of our own making, with the build's required files
    /// at the given sizes (`None`: left out).
    fn package(name: &str, sizes: &[Option<u64>]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-game-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, size) in KNOWN_BUILDS[0].required_files.iter().zip(sizes) {
            if let Some(size) = size {
                let path = file
                    .path
                    .split('/')
                    .fold(dir.clone(), |p, part| p.join(part));
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::File::create(&path)
                    .unwrap()
                    .set_len(*size)
                    .unwrap();
            }
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_complete_package_passes() {
        let build = &KNOWN_BUILDS[0];
        let sizes: Vec<_> = build.required_files.iter().map(|f| Some(f.size)).collect();
        let dir = package("complete", &sizes);
        assert_eq!(check_package(build, &dir), PackageCheck::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_or_resized_file_is_named() {
        let build = &KNOWN_BUILDS[0];
        let none: Vec<_> = build.required_files.iter().map(|_| None).collect();
        let dir = package("missing", &none);
        let check = check_package(build, &dir);
        assert_eq!(check.missing.len(), build.required_files.len());
        assert!(check.other_size.is_empty());
        let _ = std::fs::remove_dir_all(&dir);

        let short: Vec<_> = build
            .required_files
            .iter()
            .map(|f| Some(f.size / 2))
            .collect();
        let dir = package("short", &short);
        let check = check_package(build, &dir);
        assert!(check.missing.is_empty());
        assert_eq!(
            check
                .other_size
                .iter()
                .map(|(f, n)| (f.path, *n))
                .collect::<Vec<_>>(),
            build
                .required_files
                .iter()
                .map(|f| (f.path, f.size / 2))
                .collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
