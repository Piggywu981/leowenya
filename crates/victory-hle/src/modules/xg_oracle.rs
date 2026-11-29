//! Serve the title's `xg_xs.dll` imports from Microsoft's own offline PC
//! library, when the operator points `VICTORY_XG_DLL` at it and asks for
//! `VICTORY_XG_MODE=real`. The DLL is never shipped; it is the operator's
//! own copy of the GDK's texture-layout library.
//!
//! In `real` mode the two imports the title uses (`XGSuggestSwizzleMode` and
//! `XGCreateTextureComputer`) are forwarded unchanged. The computer object
//! the real library returns carries its own vtable, so every later method
//! call (layout, copies, tiling, release) lands in the real library too —
//! there is nothing of ours to keep in sync.
//!
//! With no DLL named, or any mode other than `real`, this module is inert
//! and the HLE implementation in `xg.rs` serves the title as before.
#![allow(non_snake_case)]
// Title code and the real library pass pointers they trust.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::OnceLock;

use super::xg::ResourceDesc;
use super::xgameruntime::HRESULT;

type Suggest = unsafe extern "system" fn(*const ResourceDesc, u32, *mut u32) -> HRESULT;
type Create = unsafe extern "system" fn(*const ResourceDesc, *mut *mut c_void) -> HRESULT;

pub struct Oracle {
    suggest: Suggest,
    create: Create,
    pub real: bool,
}

/// The loaded library, if `VICTORY_XG_DLL` names one that loads.
pub fn get() -> Option<&'static Oracle> {
    static ORACLE: OnceLock<Option<Oracle>> = OnceLock::new();
    ORACLE.get_or_init(load).as_ref()
}

#[cfg(windows)]
fn load() -> Option<Oracle> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        LoadLibraryExW,
    };
    let path = match std::env::var_os("VICTORY_XG_DLL") {
        Some(p) => p,
        None => {
            tracing::warn!("xg oracle: VICTORY_XG_DLL not set; staying on HLE");
            return None;
        }
    };
    tracing::warn!(?path, mode = ?std::env::var("VICTORY_XG_MODE").ok(), "xg oracle: load attempt");
    let wide: Vec<u16> = path.encode_wide().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated path; the library stays loaded for the process.
    let module = unsafe {
        LoadLibraryExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        )
    };
    if module.is_null() {
        // SAFETY: no precondition.
        let error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        tracing::error!(?path, error, "xg oracle: the library did not load");
        return None;
    }
    // SAFETY: exports of the loaded module.
    let (suggest, create) = unsafe {
        (
            GetProcAddress(module, c"XGSuggestSwizzleMode".as_ptr().cast()),
            GetProcAddress(module, c"XGCreateTextureComputer".as_ptr().cast()),
        )
    };
    let (Some(suggest), Some(create)) = (suggest, create) else {
        tracing::error!(?path, "xg oracle: exports missing");
        return None;
    };
    let real = mode_is_real(std::env::var("VICTORY_XG_MODE").ok().as_deref());
    tracing::info!(?path, real, "xg oracle loaded");
    type Proc = unsafe extern "system" fn() -> isize;
    Some(Oracle {
        // SAFETY: the exports have the signatures the title calls them with.
        suggest: unsafe { std::mem::transmute::<Proc, Suggest>(suggest) },
        // SAFETY: as above.
        create: unsafe { std::mem::transmute::<Proc, Create>(create) },
        real,
    })
}

#[cfg(not(windows))]
fn load() -> Option<Oracle> {
    None
}

/// Whether `VICTORY_XG_MODE=real` asks for the real library to serve the title
/// (anything else, or no value, keeps our HLE implementation).
fn mode_is_real(mode: Option<&str>) -> bool {
    mode == Some("real")
}

impl Oracle {
    /// `(desc, flags, out layout)` passed on to the real library unchanged.
    pub fn suggest(&self, desc: *const ResourceDesc, flags: u32, out: *mut u32) -> HRESULT {
        // SAFETY: the title's arguments, passed on unchanged.
        unsafe { (self.suggest)(desc, flags, out) }
    }

    /// `(desc, out computer)` passed on to the real library unchanged.
    pub fn create(&self, desc: *const ResourceDesc, out: *mut *mut c_void) -> HRESULT {
        // SAFETY: the title's arguments, passed on unchanged.
        unsafe { (self.create)(desc, out) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_defaults_to_hle() {
        assert!(!mode_is_real(None));
        assert!(!mode_is_real(Some("compare")));
        assert!(!mode_is_real(Some("")));
        assert!(mode_is_real(Some("real")));
    }
}
