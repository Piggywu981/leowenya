//! NVIDIA's Aftermath on Windows (`VICTORY_AFTERMATH=<folder>`): the card
//! driver's own record of a fault, taken by the program itself.
//!
//! For a device that asked, the driver keeps what the card was at when it
//! stopped — the kind of fault, the faulting address, the resource it lay in,
//! the shaders that ran — and NVIDIA's library asks for that record and is
//! handed it as a dump. The dump is what Nsight Graphics opens; without the
//! library the record goes only to its crash-dump monitor, which must be
//! installed and running, with the driver's setting changed for the whole
//! machine. The folder then holds, for a fault,
//! `victory-<pid>-<date>_<time>.nv-gpudmp`.
//!
//! The declarations here are written from the Aftermath SDK's headers (API
//! version 2.27, `GFSDK_Aftermath_Version_API = 0x21B`), which are not in this
//! tree: the library is found by name, `GFSDK_Aftermath_Lib.x64.dll` in
//! `VICTORY_AFTERMATH_PATH` else beside the program, and nothing is loaded
//! unless the switch names a folder. Nothing is done under Wine either, where
//! D3D12 is vkd3d-proton and not NVIDIA's driver (the library loads there and
//! refuses to enable dumps: "driver version not supported").
//!
//! The driver's features asked for: resource tracking and the shaders' debug
//! information. Not its shader error reporting, with which the card stops at
//! reads it otherwise lets pass; not event markers, which this layer does not
//! set; not call stacks.
//!
//! This complements `VICTORY_D3D12_DRED`, which reads the device-removed data
//! D3D12 itself keeps (the breadcrumb and the faulting address) and needs no
//! vendor library: DRED says which command stopped the card, Aftermath says
//! which resource and which shader were in it, in a file a debugger opens.
//!
//! `shortcut:` the dump is not decoded here. Their `aftermath.rs` also loads
//! `GpuCrashDump_CreateDecoder`/`GenerateJSON`/`GetJSON` to write the same
//! fault as `.json`, and `GetShaderDebugInfoIdentifier` to write the shaders'
//! line tables as `.nvdbg`; both are mechanical ports of SDK declarations and
//! neither has been exercised here (the library is not installed on this
//! machine, so only the paths below that need no library are tested).
//!
//! (From CNF-Larp `crates/larp-gpu/src/aftermath.rs`, GPL-3.0-or-later like
//! this tree.)

use std::ffi::{c_char, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::core::Interface;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// `GFSDK_Aftermath_Version_API`: the library refuses another.
const API: u32 = 0x21B;
const DLL: &str = "GFSDK_Aftermath_Lib.x64.dll";

/// `GFSDK_Aftermath_GpuCrashDumpWatchedApiFlags_DX`.
const WATCH_DX: u32 = 0x1;
/// `GFSDK_Aftermath_GpuCrashDumpFeatureFlags_DeferDebugInfoCallbacks`: the
/// library keeps the shaders' debug information and hands over, at a dump,
/// only that of the shaders in it (else one call for every shader the driver
/// compiles).
const DEFER_DEBUG_INFO: u32 = 0x1;
/// `GFSDK_Aftermath_FeatureFlags_EnableResourceTracking` and
/// `_GenerateShaderDebugInfo`.
const FEATURES: u32 = 0x2 | 0x8;
/// `GFSDK_Aftermath_GpuCrashDumpDescriptionKey_ApplicationName`.
const KEY_APPLICATION: u32 = 0x1;

/// `GFSDK_Aftermath_CrashDump_Status`.
const NOT_STARTED: u32 = 0;
const COLLECTING_FAILED: u32 = 2;
const FINISHED: u32 = 4;
const UNKNOWN: u32 = 5;

/// `GFSDK_Aftermath_GpuCrashDumpCb`: the data, its size, the user pointer.
type DataCb = unsafe extern "C" fn(*const c_void, u32, *mut c_void);
/// `PFN_GFSDK_Aftermath_AddGpuCrashDumpDescription`.
type AddDescription = unsafe extern "C" fn(u32, *const c_char);
/// `GFSDK_Aftermath_GpuCrashDumpDescriptionCb`.
type DescriptionCb = unsafe extern "C" fn(AddDescription, *mut c_void);

/// `GFSDK_Aftermath_EnableGpuCrashDumps(version, watched APIs, flags, dump
/// callback, debug information callback, description callback, marker
/// callback, user pointer)`.
type Enable = unsafe extern "C" fn(
    u32,
    u32,
    u32,
    Option<DataCb>,
    Option<DataCb>,
    Option<DescriptionCb>,
    *const c_void,
    *mut c_void,
) -> u32;
/// `GFSDK_Aftermath_DX12_Initialize(version, flags, device)`.
type Initialize = unsafe extern "C" fn(u32, u32, *mut c_void) -> u32;
/// `GFSDK_Aftermath_GetCrashDumpStatus(out status)`.
type Status = unsafe extern "C" fn(*mut u32) -> u32;

/// The library with crash dumps enabled.
struct Lib {
    initialize: Initialize,
    status: Status,
}

static LIB: OnceLock<Lib> = OnceLock::new();

/// The dumps' folder, if the switch is set and this is Windows itself.
fn folder() -> Option<&'static PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let folder = std::env::var_os("VICTORY_AFTERMATH").filter(|v| !v.is_empty())?;
            if wine() {
                tracing::warn!("Aftermath (VICTORY_AFTERMATH): not under Wine; off");
                return None;
            }
            Some(PathBuf::from(folder))
        })
        .as_ref()
}

/// Whether this is Wine (`ntdll`'s wine_get_version export).
fn wine() -> bool {
    static WINE: OnceLock<bool> = OnceLock::new();
    *WINE.get_or_init(|| {
        let wide: Vec<u16> = "ntdll\0".encode_utf16().collect();
        // SAFETY: a null-terminated module name; the module stays loaded.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        !module.is_null()
            // SAFETY: a null-terminated export name, a module that stays loaded.
            && unsafe { GetProcAddress(module, c"wine_get_version".as_ptr().cast()) }.is_some()
    })
}

/// Whether Aftermath is asked for.
pub(crate) fn wanted() -> bool {
    folder().is_some()
}

/// `GFSDK_Aftermath_SUCCEED`: a result whose high nibble is not `0xBAD`.
fn ok(result: u32) -> bool {
    result & 0xFFF0_0000 != 0xBAD0_0000
}

/// A `GFSDK_Aftermath_Result` for the log: the failures of enabling and of the
/// device's initialisation by name.
fn said(result: u32) -> String {
    let name = match result {
        0xBAD0_0001 => "the library is of another API version",
        0xBAD0_0003 => "not an NVIDIA card",
        0xBAD0_0007 => "the driver's NvAPI is too old",
        0xBAD0_0009 => "already initialised",
        0xBAD0_000B => "the driver failed to initialise it",
        0xBAD0_000C => "the driver is too old",
        0xBAD0_0014 => "this D3D12 runtime is not supported",
        0xBAD0_0015 => "a tool that intercepts D3D12 is in the process (PIX)",
        0xBAD0_0016 => {
            "forced off for this user (registry, NVIDIA Corporation\\Nsight Aftermath\\ForceOff)"
        }
        _ => "",
    };
    if name.is_empty() {
        format!("result {result:#x}")
    } else {
        format!("{name} (result {result:#x})")
    }
}

/// Loads the library and enables crash dumps, if the switch is set; says why
/// not. Called before the host device is made: the library takes no device
/// made earlier.
pub(crate) fn enable() {
    if !wanted() {
        return;
    }
    let Some(folder) = folder() else { return };
    if let Err(error) = std::fs::create_dir_all(folder) {
        tracing::warn!(
            folder = %folder.display(),
            %error,
            "Aftermath: the dumps' folder cannot be made; off"
        );
        return;
    }
    let path = match std::env::var_os("VICTORY_AFTERMATH_PATH").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir).join(DLL),
        None => PathBuf::from(DLL),
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a null-terminated path; the module stays loaded for the run.
    let module = unsafe { LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        let error = std::io::Error::last_os_error();
        tracing::warn!(
            path = %path.display(),
            %error,
            "Aftermath: the library did not load (VICTORY_AFTERMATH_PATH names its folder, else it lies beside the program); off"
        );
        return;
    }
    // An export of the library as the function its header declares, which the
    // type it is given names.
    macro_rules! export {
        ($name:literal, $kind:ty) => {{
            // SAFETY: a null-terminated name, a module that stays loaded.
            match unsafe { GetProcAddress(module, concat!($name, "\0").as_ptr()) } {
                // SAFETY: the export has the signature the header gives it,
                // which `$kind` is.
                Some(export) => unsafe {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(export)
                },
                None => {
                    tracing::warn!(
                        path = %path.display(),
                        "Aftermath: the library has no {}; off",
                        $name
                    );
                    return;
                }
            }
        }};
    }
    let enable: Enable = export!("GFSDK_Aftermath_EnableGpuCrashDumps", Enable);
    let lib = Lib {
        initialize: export!("GFSDK_Aftermath_DX12_Initialize", Initialize),
        status: export!("GFSDK_Aftermath_GetCrashDumpStatus", Status),
    };
    // SAFETY: the call as the header declares it; the callbacks are functions
    // of ours that live as long as the process, and none of them runs before a
    // device has faulted.
    let result = unsafe {
        enable(
            API,
            WATCH_DX,
            DEFER_DEBUG_INFO,
            Some(on_dump),
            None,
            Some(on_description),
            std::ptr::null(),
            std::ptr::null_mut(),
        )
    };
    if !ok(result) {
        tracing::warn!(result = %said(result), "Aftermath: crash dumps cannot be enabled; off");
        return;
    }
    let _ = LIB.set(lib);
    tracing::info!(
        folder = %folder.display(),
        "Aftermath on: a fault writes a dump there (Nsight Graphics opens it)"
    );
}

/// Enables the library for one device, and watches for a dump.
pub(crate) fn attach(device: &ID3D12Device) {
    let Some(lib) = LIB.get() else { return };
    let device: *mut c_void = device.as_raw();
    // SAFETY: the call as the header declares it, on a device of this
    // process that outlives the run's use of it.
    let result = unsafe { (lib.initialize)(API, FEATURES, device) };
    if !ok(result) {
        tracing::warn!(result = %said(result), "Aftermath: not enabled for this device");
        return;
    }
    tracing::info!("Aftermath: the device is watched");
    let status = lib.status;
    // One thread for the whole run: the dump is written by the library while
    // the card is stopped, and the status says when it is done.
    let spawned = std::thread::Builder::new()
        .name("victory-aftermath".to_owned())
        .spawn(move || watch(status));
    if let Err(error) = spawned {
        tracing::warn!(%error, "Aftermath: the dump watcher did not start");
    }
}

/// Waits for a dump after a fault, saying how it ended.
fn watch(status: unsafe extern "C" fn(*mut u32) -> u32) {
    let mut last = NOT_STARTED;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let mut now = NOT_STARTED;
        // SAFETY: the call as the header declares it, an out-parameter of ours.
        let result = unsafe { status(&mut now) };
        if !ok(result) {
            tracing::warn!(result = %said(result), "Aftermath: the dump's status cannot be read");
            return;
        }
        if now == last {
            continue;
        }
        last = now;
        match now {
            NOT_STARTED => {}
            COLLECTING_FAILED => {
                tracing::warn!("Aftermath: the fault's dump could not be collected");
                return;
            }
            FINISHED => {
                tracing::info!("Aftermath: the fault's dump is written");
                return;
            }
            UNKNOWN => {
                tracing::warn!("Aftermath: the dump's status is unknown");
                return;
            }
            other => tracing::info!(status = other, "Aftermath: the dump is being collected"),
        }
    }
}

/// `GFSDK_Aftermath_GpuCrashDumpCb`: the dump, written where the switch says.
unsafe extern "C" fn on_dump(data: *const c_void, size: u32, _user: *mut c_void) {
    let Some(folder) = folder() else { return };
    if data.is_null() || size == 0 {
        tracing::warn!("Aftermath: a dump of no bytes");
        return;
    }
    // SAFETY: the library hands over `size` bytes at `data` for the length of
    // this call.
    let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) };
    let name = format!("victory-{}-{}.nv-gpudmp", std::process::id(), stamp());
    match std::fs::write(folder.join(&name), bytes) {
        Ok(()) => tracing::info!(
            file = %folder.join(&name).display(),
            bytes = size,
            "Aftermath: a fault's dump is written (Nsight Graphics opens it)"
        ),
        Err(error) => tracing::warn!(name, %error, "Aftermath: the dump cannot be written"),
    }
}

/// `GFSDK_Aftermath_GpuCrashDumpDescriptionCb`: what the dump says it is of.
unsafe extern "C" fn on_description(add: AddDescription, _user: *mut c_void) {
    // SAFETY: the library passes the callback its own adder, which reads the
    // key and a null-terminated string for the length of this call.
    unsafe { add(KEY_APPLICATION, c"victory".as_ptr()) };
}

/// `<date>_<time>` in UTC, the way the dump's name carries it.
fn stamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (year, month, day) = civil((seconds / 86_400) as i64);
    let rest = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}_{:02}-{:02}-{:02}",
        rest / 3600,
        (rest / 60) % 60,
        rest % 60
    )
}

/// The calendar day `days` days after 1970-01-01 (Howard Hinnant's
/// `civil_from_days`), which is what the dump's name needs without a date
/// library.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_of_the_library_is_read_as_the_header_reads_it() {
        assert!(ok(0));
        assert!(ok(0x0000_0001));
        assert!(!ok(0xBAD0_0003));
        assert!(!ok(0xBAD0_0015));
    }

    #[test]
    fn the_failures_worth_naming_are_named() {
        assert!(said(0xBAD0_0003).contains("not an NVIDIA card"));
        assert!(said(0xBAD0_0015).contains("PIX"));
        assert!(said(0xBAD0_0016).contains("ForceOff"));
        // One that is not worth naming still says what it was.
        assert_eq!(said(0xBAD0_00FF), "result 0xbad000ff");
    }

    #[test]
    fn nothing_is_asked_for_without_the_switch() {
        // The suite runs with `VICTORY_AFTERMATH` unset: no folder, no
        // library, and `enable` returns without touching the disk.
        if std::env::var_os("VICTORY_AFTERMATH").is_none() {
            assert!(folder().is_none());
            assert!(!wanted());
        }
    }

    #[test]
    fn a_stamp_is_a_date_and_a_time_in_utc() {
        let stamp = stamp();
        assert_eq!(stamp.len(), 19, "{stamp}");
        let bytes: Vec<char> = stamp.chars().collect();
        for at in [4, 7] {
            assert_eq!(bytes[at], '-', "{stamp}");
        }
        assert_eq!(bytes[10], '_', "{stamp}");
        for at in [13, 16] {
            assert_eq!(bytes[at], '-', "{stamp}");
        }
        let year: i64 = stamp[..4].parse().expect("a year");
        assert!((2024..2200).contains(&year), "{stamp}");
    }

    #[test]
    fn a_day_count_is_the_calendar_day_it_names() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_723), (2024, 1, 1));
        // A leap day, and the day after it.
        assert_eq!(civil(19_782), (2024, 2, 29));
        assert_eq!(civil(19_783), (2024, 3, 1));
    }

    #[test]
    fn a_dump_is_written_under_the_name_the_switch_gave_it() {
        let folder = std::env::temp_dir().join(format!("victory-aftermath-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join(format!("victory-{}-{}.nv-gpudmp", std::process::id(), stamp()));
        let bytes = b"a fault";
        // SAFETY: the same call the callback makes, with a buffer of ours.
        let written = std::fs::write(&path, bytes).is_ok();
        assert!(written);
        assert_eq!(std::fs::read(&path).expect("the dump back"), bytes);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_name_of_a_dump_says_which_process_made_it() {
        let name = format!("victory-{}-{}.nv-gpudmp", std::process::id(), stamp());
        assert!(name.starts_with(&format!("victory-{}-", std::process::id())));
        assert!(name.ends_with(".nv-gpudmp"));
    }
}
