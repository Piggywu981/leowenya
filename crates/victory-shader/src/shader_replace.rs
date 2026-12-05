//! Our own compiled shaders in place of the translator's output, chosen by
//! the program's name.
//!
//! The translator is a general tool: it meets a program whose shape it cannot
//! express, and the answer so far has been to teach it one more shape. A
//! replacement layer is the other answer, and it costs nothing when it is not
//! used: the translation still runs, its [`HostShader`] is kept whole, and
//! only its `dxil` is swapped for a file's bytes. So a replacement binds a
//! subset of what the translation binds, and that is checked here against the
//! container's `PSV0` before the swap. The root signature, the user data, the
//! samplers and the static samplers stay the translation's — a replacement
//! that needs a different interface is not a replacement, it is a rewrite of
//! the binding model.
//!
//! The folder is `VICTORY_SHADER_REPLACE=<folder>` when that is set, else the
//! first that exists of `shader-replace` beside the executable and
//! `..\..\shader-replace` from it (the build tree: `target\<profile>\` is two
//! levels below the repository root). With neither, the layer is off and
//! nothing is read.
//!
//! A file is named `<name>.<stage>.dxil`: the sixteen hex digits our run logs
//! give a program (`emit::with_program`'s name, the first sixteen of the
//! container's blake3 — see `shader_cache::shader_variant_as`) and
//! `vertex`, `pixel`, `compute` or `mesh`. The file must be a container whose
//! only part we take is `DXIL`; a file carrying its own root signature
//! (`RTS0`) is refused, because the host's is made from the translation.
//! The container digest is set if the file's is wrong, which is what a
//! compilation without validation leaves behind.
//!
//! `shortcut:` two things the fork this comes from has and this does not yet,
//! because both wait for the layer below them: `<name>.<stage>.views`, the
//! structure views a replacement traces with ray queries (there are no
//! structure slots to name until the console's inlined BVH walk is
//! substituted), and `<name>.<stage>.interface`, the binding interface of a
//! program that does not translate at all (it is built from the console
//! layout, which is the same work). A replacement for a program that does not
//! translate is therefore not usable here yet, and is said so in one line.
//!
//! (From CNF-Larp, `crates/larp-gpu/src/shader_replace.rs`, GPL-3.0-or-later,
//! the same licence as this tree; the binding contract it follows is
//! `shaders/replace/README.md` there. Adapted to this tree's
//! [`HostShader`], whose interface is one flat set of root parameters.)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::dxbc::{Container, FourCC};
use crate::dxil::{DxilProgram, ShaderKind};
use crate::emit::{HostShader, ROOT_CBV_SPACE, SAMPLER_SPACE, USER_DATA_SPACE};
use crate::native::HwStage;

/// The stages a replacement can be for, as the layer names them.
const STAGES: [(&str, ShaderKind); 4] = [
    ("vertex", ShaderKind::Vertex),
    ("pixel", ShaderKind::Pixel),
    ("compute", ShaderKind::Compute),
    ("mesh", ShaderKind::Mesh),
];

/// The layer's name of a translated program's stage.
pub fn stage_name(stage: HwStage) -> Option<&'static str> {
    match stage {
        HwStage::Vs => Some("vertex"),
        HwStage::Ps => Some("pixel"),
        HwStage::Cs => Some("compute"),
        HwStage::Ms => Some("mesh"),
        _ => None,
    }
}

/// A resource bound by register, as `PSV0` lists it.
#[derive(Debug, Clone, Copy)]
struct Binding {
    /// PSV resource type: 1 sampler, 2 CBV, 3 to 5 SRV (typed, raw,
    /// structured), 6 to 9 UAV (the same, and structured with a counter).
    kind: u32,
    space: u32,
    lower: u32,
    upper: u32,
    /// Whether the resource is a `RaytracingAccelerationStructure` (DXIL
    /// resource kind 16, in the records of `PSV0` version 1 and later; a raw
    /// SRV by its type).
    structure: bool,
}

/// DXIL's resource kind of a `RaytracingAccelerationStructure`.
const KIND_STRUCTURE: u32 = 16;

impl std::fmt::Display for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (class, what) = match self.kind {
            4 if self.structure => ('t', "ray-tracing structure"),
            1 => ('s', "sampler"),
            2 => ('b', "constant buffer"),
            3 => ('t', "typed SRV"),
            4 => ('t', "raw SRV"),
            5 => ('t', "structured SRV"),
            6 => ('u', "typed UAV"),
            7 => ('u', "raw UAV"),
            8 => ('u', "structured UAV"),
            9 => ('u', "structured UAV with a counter"),
            _ => ('?', "resource of unknown type"),
        };
        write!(f, "{what} {class}{}", self.lower)?;
        if self.upper != self.lower {
            write!(f, "..{}", self.upper)?;
        }
        write!(f, " space{}", self.space)
    }
}

/// A usable file of the folder.
#[derive(Debug)]
struct File {
    path: PathBuf,
    /// The container, its digest set if the file's did not match.
    bytes: Vec<u8>,
    /// Whether the file's digest was wrong (zero: compiled without
    /// validation) and was set.
    digest_set: bool,
    bindings: Vec<Binding>,
}

/// The usable files of the folder, or why the folder was not read.
static FOLDER: OnceLock<Result<HashMap<(String, &'static str), File>, String>> = OnceLock::new();

/// Programs replaced; files refused (when the folder was read, or at a
/// program's first use); files for programs that do not translate.
static REPLACED: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static UNTRANSLATED: AtomicU64 = AtomicU64::new(0);

/// The usable file for program `name` of `stage`.
fn file(name: &str, stage: &str) -> Option<&'static File> {
    let stage = STAGES.iter().find(|s| s.0 == stage)?.0;
    files()?.get(&(name.to_owned(), stage))
}

/// Reads the folder, once. Called at the start of a run, before any program
/// is translated; a folder named by the switch that cannot be read is an
/// error, and one that is not named at all leaves the layer off.
pub fn open() -> Result<(), String> {
    FOLDER.get_or_init(init).as_ref().map(|_| ()).map_err(Clone::clone)
}

/// The folder the layer reads, when it reads one.
pub fn folder() -> Option<&'static Path> {
    files().and_then(|files| files.values().next().map(|f| f.path.parent().unwrap_or(Path::new("."))))
}

fn init() -> Result<HashMap<(String, &'static str), File>, String> {
    match folder_for_read()? {
        Some(dir) => read(&dir),
        None => Ok(HashMap::new()),
    }
}

/// The usable files, read by [`open`] at the start; `None` when the folder
/// could not be read (said once, by [`open`]).
fn files() -> Option<&'static HashMap<(String, &'static str), File>> {
    FOLDER.get().and_then(|f| f.as_ref().ok())
}

/// The replacements' folder: `VICTORY_SHADER_REPLACE` when set (and then it
/// must exist), else the first that exists of `<executable's
/// folder>\shader-replace` and `<executable's folder>\..\..\shader-replace`;
/// `None` when there is none, which leaves the layer off.
fn folder_for_read() -> Result<Option<PathBuf>, String> {
    if let Some(dir) = std::env::var_os("VICTORY_SHADER_REPLACE") {
        let dir = PathBuf::from(dir);
        if !dir.is_dir() {
            return Err(format!(
                "VICTORY_SHADER_REPLACE: {} is not a folder",
                dir.display()
            ));
        }
        return Ok(Some(dir));
    }
    let Ok(exe) = std::env::current_exe() else {
        return Ok(None);
    };
    let at = exe.parent().unwrap_or(Path::new("."));
    let looked: Vec<PathBuf> = [Some(at), at.parent().and_then(Path::parent)]
        .into_iter()
        .flatten()
        .map(|d| d.join("shader-replace"))
        .collect();
    Ok(looked.into_iter().find(|d| d.is_dir()))
}

fn read(dir: &Path) -> Result<HashMap<(String, &'static str), File>, String> {
    let mut files = HashMap::new();
    let mut refused = 0u64;
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("the replacement shaders' folder {} cannot be read: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    paths.sort();
    for path in paths {
        match load(&path) {
            Ok((key, file)) => {
                files.insert(key, file);
            }
            Err(why) => {
                refused += 1;
                eprintln!(
                    "shader replacement refused: {}: {why}; the translation is used",
                    path.display()
                );
            }
        }
    }
    REFUSED.fetch_add(refused, Relaxed);
    eprintln!(
        "shader replacements: {} usable, {refused} refused, from {}",
        files.len(),
        dir.display()
    );
    Ok(files)
}

/// The (name, stage name, stage) a file of the folder is for, by its name:
/// `<16 lower-case hex digits>.<stage>.dxil`.
fn key(name: &str) -> Option<(String, &'static str, ShaderKind)> {
    name.strip_suffix(".dxil")
        .and_then(|stem| stem.split_once('.'))
        .filter(|(hash, _)| hash.len() == 16 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .and_then(|(hash, stage)| STAGES.iter().find(|s| s.0 == stage).map(|s| (hash.to_owned(), s.0, s.1)))
}

/// A file of the folder: its key (name, stage) and contents, or why it is
/// refused.
fn load(path: &Path) -> Result<((String, &'static str), File), String> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let Some((hash, stage, kind)) = key(name) else {
        return Err(
            "not named <16 lower-case hex digits>.<vertex|pixel|compute|mesh>.dxil".to_owned(),
        );
    };
    let mut bytes = std::fs::read(path).map_err(|e| format!("unreadable: {e}"))?;
    let c = Container::parse(&bytes).map_err(|e| format!("its container does not parse ({e})"))?;
    let size = crate::dxbc::u32_at(&bytes, 0x18).map_err(|e| format!("no container size ({e})"))? as usize;
    if size != bytes.len() {
        return Err(format!("{} bytes, its container {size}", bytes.len()));
    }
    let part = c.part(FourCC::DXIL).ok_or("a container without a DXIL part")?;
    let program = DxilProgram::parse(part.data).map_err(|e| format!("its DXIL part does not parse: {e}"))?;
    if program.kind != kind {
        return Err(format!("a {:?} program, named {stage}", program.kind));
    }
    if c.part(FourCC::RTS0).is_some() {
        return Err("it has a root signature of its own (RTS0); the host's is made from the translation".to_owned());
    }
    let bindings = bindings(&c)?;
    let digest = crate::emit::container_digest(&bytes);
    let digest_set = bytes[4..20] != digest;
    if digest_set {
        bytes[4..20].copy_from_slice(&digest);
    }
    Ok((
        (hash, stage),
        File {
            path: path.to_owned(),
            bytes,
            digest_set,
            bindings,
        },
    ))
}

/// The resources a container binds by register (`PSV0`: the runtime info's
/// size and the info, the resource count, the record size, the records, each
/// starting type, space, lower and upper register, from version 1 (24-byte
/// records) then the resource kind and flags).
fn bindings(c: &Container<'_>) -> Result<Vec<Binding>, String> {
    let psv = c.part(FourCC::PSV0).ok_or("no PSV0 part: its bindings cannot be checked")?.data;
    let word = |at: usize| {
        psv.get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")))
            .ok_or_else(|| "a PSV0 part cut short".to_owned())
    };
    let info = word(0)? as usize;
    let count = word(4 + info)? as usize;
    if count == 0 {
        return Ok(Vec::new());
    }
    let stride = word(8 + info)? as usize;
    if stride < 16 {
        return Err(format!("PSV0 resource records of {stride} bytes"));
    }
    (0..count)
        .map(|i| {
            let at = 12 + info + i * stride;
            Ok(Binding {
                kind: word(at)?,
                space: word(at + 4)?,
                lower: word(at + 8)?,
                upper: word(at + 12)?,
                structure: stride >= 24 && word(at + 16)? == KIND_STRUCTURE,
            })
        })
        .collect()
}

/// Whether the host's root signature declares register `register` of binding
/// `b`'s kind for the program the translation describes: user data as root
/// constants at `b0 space0`, root views at `b/t/u<root parameter space1>`
/// (SRVs and UAVs are raw views), immediate samplers at `s<n> space0`.
///
/// A structure binds nowhere here: this tree has no structure slots yet
/// (`shortcut:` the substitution of the console's inlined BVH walk is what
/// declares them), so a replacement that traces is refused rather than bound
/// to a slot the host does not declare.
fn declared(host: &HostShader, b: &Binding, register: u32) -> bool {
    let root = |slots: &[u8]| b.space == ROOT_CBV_SPACE && u8::try_from(register).is_ok_and(|r| slots.contains(&r));
    match b.kind {
        2 => (b.space == USER_DATA_SPACE && register == 0 && host.user_data_dwords() > 0) || root(&host.root_cbvs),
        4 => !b.structure && root(&host.root_srvs),
        7 => root(&host.root_uavs),
        1 => b.space == SAMPLER_SPACE && (register as usize) < host.static_samplers.len(),
        _ => false,
    }
}

/// What the host declares, for the log.
fn interface(host: &HostShader) -> String {
    let slots = |s: &[u8]| s.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    format!(
        "user data b0 space0 {} dwords; root CBVs b space1 [{}]; raw SRVs t space1 [{}]; raw UAVs u space1 [{}]; \
         immediate samplers s0..s{} space0",
        host.user_data_dwords(),
        slots(&host.root_cbvs),
        slots(&host.root_srvs),
        slots(&host.root_uavs),
        host.static_samplers.len() as i64 - 1,
    )
}

/// Puts the replacement for program `name` in place of `host`'s code, if the
/// folder has a usable one and the replacement binds nothing the host does not
/// declare. The file's path when it did.
pub fn apply(name: &str, host: &mut HostShader) -> Option<&'static Path> {
    let stage = stage_name(host.stage)?;
    let file = file(name, stage)?;
    let undeclared = file.bindings.iter().find(|b| {
        let unbounded = b.upper < b.lower || b.upper - b.lower >= 256;
        unbounded || (b.lower..=b.upper).any(|r| !declared(host, b, r))
    });
    if let Some(b) = undeclared {
        REFUSED.fetch_add(1, Relaxed);
        eprintln!(
            "shader replacement refused: {} binds {b}, which the host does not declare for this program (it \
             declares: {}); the translation is used",
            file.path.display(),
            interface(host)
        );
        return None;
    }
    // Only the code is replaced: the interface (root signature, user data,
    // samplers) stays the translation's.
    host.dxil = file.bytes.clone();
    REPLACED.fetch_add(1, Relaxed);
    eprintln!(
        "shader replaced: {name}.{stage} from {} ({} bytes, digest {}); it declares {}",
        file.path.display(),
        file.bytes.len(),
        if file.digest_set { "set (the file's did not match)" } else { "kept" },
        interface(host)
    );
    Some(&file.path)
}

/// Program `name` of `stage` does not translate: said if the folder has a
/// replacement for it, which then is not used.
pub fn untranslated(name: &str, stage: &str) {
    if file(name, stage).is_none() {
        return;
    }
    UNTRANSLATED.fetch_add(1, Relaxed);
    eprintln!(
        "shader replacement not used: {name}.{stage} does not translate, and its binding interface comes from the \
         translation"
    );
}

/// Programs replaced, files refused, and files for programs that do not
/// translate, since the start.
pub fn counts() -> [u64; 3] {
    [
        REPLACED.load(Relaxed),
        REFUSED.load(Relaxed),
        UNTRANSLATED.load(Relaxed),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `PSV0` part: the runtime info's size (0), the resource count, the
    /// record size, then one record per resource.
    fn psv(resources: &[(u32, u32, u32, u32)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(0u32.to_le_bytes());
        out.extend((resources.len() as u32).to_le_bytes());
        out.extend(24u32.to_le_bytes());
        for &(kind, space, lower, upper) in resources {
            out.extend(kind.to_le_bytes());
            out.extend(space.to_le_bytes());
            out.extend(lower.to_le_bytes());
            out.extend(upper.to_le_bytes());
            out.extend(0u32.to_le_bytes());
            out.extend(0u32.to_le_bytes());
        }
        out
    }

    /// A compute program of the Xbox layout `DxilProgram::parse` accepts.
    fn compute_program() -> Vec<u8> {
        let mut bitcode = vec![0x42, 0x43, 0xC0, 0xDE];
        bitcode.extend_from_slice(&[0xAA; 12]);
        let mut bytes = Vec::new();
        let size = 24 + bitcode.len();
        bytes.extend_from_slice(&((5u32 << 16) | 0x65).to_le_bytes());
        bytes.extend_from_slice(&((size / 4) as u32).to_le_bytes());
        bytes.extend_from_slice(b"DXIL");
        bytes.extend_from_slice(&0x105u32.to_le_bytes());
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&(bitcode.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&bitcode);
        bytes
    }

    /// A container with the digest a validated compilation leaves
    /// (`dxbc::build` writes zeros: it is not the one D3D12 checks).
    fn container(parts: &[(FourCC, &[u8])]) -> Vec<u8> {
        let mut bytes = crate::dxbc::build(parts);
        let digest = crate::emit::container_digest(&bytes);
        bytes[4..20].copy_from_slice(&digest);
        bytes
    }

    fn host() -> HostShader {
        HostShader {
            stage: HwStage::Cs,
            dxil: vec![1, 2, 3],
            user_data: vec![crate::emit::UserData {
                index: 0,
                slot: 2,
                root: crate::native::RootType::Constants,
                dword: 0,
            }],
            samplers: Vec::new(),
            static_samplers: Vec::new(),
            root_cbvs: Vec::new(),
            root_srvs: vec![7],
            root_uavs: vec![3],
            root_indexed_views: Vec::new(),
            ray_queries: Default::default(),
        }
    }

    #[test]
    fn a_file_is_named_by_sixteen_hex_digits_and_a_stage() {
        assert!(key("0123456789abcdef.compute.dxil").is_some());
        assert!(key("0123456789ABCDEF.compute.dxil").is_none(), "upper case is not the layer's name");
        assert!(key("0123456789abcde.compute.dxil").is_none(), "fifteen digits");
        assert!(key("0123456789abcdef.geometry.dxil").is_none(), "a stage there are no replacements for");
        assert!(key("0123456789abcdef.compute.views").is_none(), "not a container");
        let (hash, stage, kind) = key("0123456789abcdef.mesh.dxil").unwrap();
        assert_eq!((hash.as_str(), stage, kind), ("0123456789abcdef", "mesh", ShaderKind::Mesh));
    }

    #[test]
    fn bindings_are_read_from_the_psv0_records() {
        let p = psv(&[(2, 0, 0, 0), (4, 1, 7, 7), (7, 1, 3, 4)]);
        let bytes = container(&[(FourCC::PSV0, &p)]);
        let c = Container::parse(&bytes).unwrap();
        let b = bindings(&c).unwrap();
        assert_eq!(b.len(), 3);
        assert_eq!((b[0].kind, b[0].space, b[0].lower, b[0].upper), (2, 0, 0, 0));
        assert_eq!((b[1].kind, b[1].space, b[1].lower), (4, 1, 7));
        assert!(!b[1].structure);
        assert_eq!((b[2].lower, b[2].upper), (3, 4), "a range of UAVs");
        assert_eq!(b[1].to_string(), "raw SRV t7 space1");
        assert_eq!(b[2].to_string(), "raw UAV u3..4 space1");
    }

    #[test]
    fn a_structure_binding_is_not_declared_and_a_raw_one_is() {
        let host = host();
        let raw = Binding {
            kind: 4,
            space: 1,
            lower: 7,
            upper: 7,
            structure: false,
        };
        let structure = Binding {
            structure: true,
            ..raw
        };
        assert!(declared(&host, &raw, 7));
        assert!(!declared(&host, &structure, 7), "no structure slots here yet");
        assert!(!declared(&host, &raw, 6), "a slot the program does not use");
        let cbv = Binding {
            kind: 2,
            space: 0,
            lower: 0,
            upper: 0,
            structure: false,
        };
        assert!(declared(&host, &cbv, 0), "user data is b0 space0");
        assert!(!declared(&host, &Binding { space: 1, ..cbv }, 0));
    }

    /// A folder with one replacement for `name`, read by this test alone.
    fn folder_with(name: &str, stage: &str, bytes: &[u8]) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "victory-replace-{}-{}",
            std::process::id(),
            N.fetch_add(1, Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.{stage}.dxil")), bytes).unwrap();
        dir
    }

    #[test]
    fn a_file_whose_program_is_not_its_stage_is_refused() {
        let program = compute_program();
        let bytes = container(&[(FourCC::DXIL, &program), (FourCC::PSV0, &psv(&[]))]);
        let dir = folder_with("0123456789abcdef", "pixel", &bytes);
        let why = load(&dir.join("0123456789abcdef.pixel.dxil")).unwrap_err();
        assert!(why.contains("a Compute program, named pixel"), "{why}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_carries_its_own_root_signature_is_refused() {
        let program = compute_program();
        let bytes = container(&[
            (FourCC::DXIL, &program),
            (FourCC::PSV0, &psv(&[])),
            (FourCC::RTS0, &[0; 8]),
        ]);
        let dir = folder_with("0123456789abcdef", "compute", &bytes);
        let why = load(&dir.join("0123456789abcdef.compute.dxil")).unwrap_err();
        assert!(why.contains("root signature of its own"), "{why}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_whose_digest_is_wrong_has_it_set_and_one_that_is_right_keeps_it() {
        let program = compute_program();
        let bytes = container(&[(FourCC::DXIL, &program), (FourCC::PSV0, &psv(&[(2, 0, 0, 0)]))]);
        let good = crate::emit::container_digest(&bytes);
        let dir = folder_with("0123456789abcdef", "compute", &bytes);
        let path = dir.join("0123456789abcdef.compute.dxil");
        let (_, file) = load(&path).unwrap();
        assert!(!file.digest_set, "a container with the digest D3D12 checks keeps it");
        assert_eq!(&file.bytes[4..20], &good);
        // A compilation without validation leaves it zero.
        let mut zeroed = bytes.clone();
        zeroed[4..20].copy_from_slice(&[0; 16]);
        std::fs::write(&path, &zeroed).unwrap();
        let (_, file) = load(&path).unwrap();
        assert!(file.digest_set);
        assert_eq!(&file.bytes[4..20], &good, "the digest the container must carry");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_replacement_takes_the_code_and_leaves_the_interface() {
        let program = compute_program();
        let bytes = container(&[
            (FourCC::DXIL, &program),
            (FourCC::PSV0, &psv(&[(2, 0, 0, 0), (4, 1, 7, 7), (7, 1, 3, 3)])),
        ]);
        let dir = folder_with("0123456789abcdef", "compute", &bytes);
        let (key, file) = load(&dir.join("0123456789abcdef.compute.dxil")).unwrap();
        // What `apply` does once the folder is the one this test made.
        let mut host = host();
        let before = host.clone();
        let undeclared = file.bindings.iter().find(|b| {
            let unbounded = b.upper < b.lower || b.upper - b.lower >= 256;
            unbounded || (b.lower..=b.upper).any(|r| !declared(&host, b, r))
        });
        assert!(undeclared.is_none(), "every binding is declared: {undeclared:?}");
        host.dxil = file.bytes.clone();
        assert_eq!(host.dxil[20..], bytes[20..], "the code is the file's, byte for byte");
        assert_eq!(&host.dxil[4..20], &crate::emit::container_digest(&bytes));
        assert_eq!(host.root_srvs, before.root_srvs, "the interface is the translation's");
        assert_eq!(host.user_data, before.user_data);
        assert_eq!(host.stage, HwStage::Cs);
        assert_eq!(key.0, "0123456789abcdef");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_replacement_that_binds_an_undeclared_slot_is_refused() {
        let program = compute_program();
        // A structured UAV at u9, which this host does not declare.
        let bytes = container(&[
            (FourCC::DXIL, &program),
            (FourCC::PSV0, &psv(&[(8, 1, 9, 9)])),
        ]);
        let dir = folder_with("0123456789abcdef", "compute", &bytes);
        let (_, file) = load(&dir.join("0123456789abcdef.compute.dxil")).unwrap();
        let host = host();
        let refused = file
            .bindings
            .iter()
            .any(|b| (b.lower..=b.upper).any(|r| !declared(&host, b, r)));
        assert!(refused, "a typed UAV has no slot the host declares");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_program_with_no_folder_named_is_left_alone() {
        // `open` with no switch and no `shader-replace` beside the test binary.
        if std::env::var_os("VICTORY_SHADER_REPLACE").is_none() {
            open().unwrap();
            assert!(files().is_none_or(|files| files.is_empty()), "no folder, no replacements");
            assert_eq!(counts()[0], 0);
        }
    }
}
