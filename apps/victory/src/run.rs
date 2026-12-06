use std::path::Path;

use anyhow::{Context, Result};

use crate::{Console, Unimplemented};

#[cfg(windows)]
pub fn run(
    exe: &Path,
    unimplemented: Unimplemented,
    strict: bool,
    execute: bool,
    console: Console,
) -> Result<()> {
    use std::sync::Arc;
    use victory_hle::{HleResolver, HostPolicy};
    use victory_loader::{BindReport, UnimplementedPolicy, WithTitleDlls};

    // A title that relaunched itself: the old process must be gone first.
    victory_hle::modules::lifecycle::wait_for_previous();
    let cfg = victory_core::Config::load()?;
    if let Some(dir) = cfg.prepare_page_files()? {
        victory_hle::modules::xmem::use_page_files(dir);
    }
    if std::env::var("VICTORY_CARD_CPU_FILE").as_deref() == Ok("1") {
        // cache_subdir enforces the asset policy; the absolute path survives
        // a title changing its process working directory after startup.
        let folder = cfg.cache_subdir("cpu-mirrors")?.canonicalize()?;
        victory_hle::cpu_mirror_files(folder)?;
    }
    // DLSS and frame generation (`VICTORY_DLSS`, `VICTORY_FRAMEGEN`): Streamline
    // is loaded before anything of the title or the host GPU, and fails soft;
    // only if it offers one of them does the title render through its
    // FidelityFX path, which DLSS takes over (`native_1440p::prepare_upscaler`).
    let mut asked = victory_hle::streamline::Asked::from_env().map_err(anyhow::Error::msg)?;
    asked.series_s = matches!(console, Console::SeriesS);
    // No DLAA on Series S (`Mode::on_console`): the scene stays the title's own 1280x720,
    // also when frame generation alone would keep it at the picture's size.
    if asked.fit_console() {
        println!("upscaling      no DLAA on Series S: its 1920x1080 scene stops the game at the start; the game's 1280x720 (quality) instead");
    }
    // A full-size scene fits only where it is no larger than the title's own:
    // Series X with the 1440p output (below), not its 2160p one nor Series S.
    let output_1440p = ["VICTORY_RENDER_1080P", "VICTORY_NATIVE_1440P"].iter().any(|v| std::env::var(v).as_deref() == Ok("1"));
    let full_size_fits = matches!(console, Console::SeriesX) && output_1440p;
    let mode = asked.mode.for_scene(full_size_fits);
    if mode != asked.mode {
        println!(
            "upscaling      {} needs a scene the size of the output, which the title has no room for here (only Series X with the 1440p output): {} instead",
            asked.mode.name(),
            mode.name()
        );
        asked.mode = mode;
    }
    let available = victory_hle::streamline::init(&asked);
    let pc_fsr = execute
        && !available.dlss
        && std::env::var("VICTORY_PC_FSR").as_deref() == Ok("1")
        && victory_hle::modules::fidelityfx::init_pc(&asked.fidelityfx_dir);
    let pc_fg4 = pc_fsr && asked.fsr_framegen
        && victory_hle::streamline::enable_host_fsr4(&asked.fidelityfx_dir);
    // `VICTORY_FSR_PATH=1`: the title's FidelityFX path at VICTORY_DLSS_MODE's
    // scale with its own FidelityFX upscaling (no Streamline): DLSS's
    // comparison (Series S only: see `upscaler_mode`).
    let fsr_path = std::env::var_os("VICTORY_FSR_PATH").is_some_and(|v| v == "1");
    // (FSR 3 frame generation reads the upscaling's inputs as DLSS Frame
    // Generation does: the title renders through its FidelityFX path too.)
    // Series S keeps its established title dimensions. Series X uses the
    // existing startup scale patch only when the host upscaler passed preflight.
    let pc_mode = pc_fsr && matches!(console, Console::SeriesX);
    let (upscaler, changed) = upscaler_mode(
        available.dlss || available.framegen || available.fsr_framegen || pc_mode || fsr_path,
        // The PC upscaler takes the title's upscalings as DLSS does, so the
        // Series X "no DLSS" refusal is not for it. Passing `available.dlss`
        // alone, as the combine did, left the title's FidelityFX path out
        // and no PC upscaler was ever made (VICTORY_PC_FSR=1 run, 2026-11-29:
        // "upscaler available", then no context created). As AwkGrep256's c2717306 had it.
        available.dlss || pc_mode,
        asked.series_s,
        asked.mode,
    );
    if pc_fsr {
        println!("upscaling      PC FidelityFX; experimental FSR 4 frame generation {}", if pc_fg4 { "requested" } else { "off" });
    }
    if let Some(why) = changed {
        println!("upscaling      {why}");
    }
    // What this card does for frame generation (also on the picture for the first seconds).
    for (i, line) in victory_hle::streamline::notice_at_start().iter().enumerate() {
        println!("{}{line}", if i == 0 { "frame gen      " } else { "               " });
    }
    // Without a playback device the title freezes at the story's loading screen (issue #305).
    if victory_hle::modules::audio::output::has_playback_device() == Some(false) {
        use victory_hle::modules::audio::output::NO_OUTPUT_NOTICE;
        for (i, line) in NO_OUTPUT_NOTICE.iter().enumerate() {
            println!("{}{line}", if i == 0 { "audio          " } else { "               " });
        }
        victory_hle::start_notice::add(&NO_OUTPUT_NOTICE);
    }
    if let Some(mode) = upscaler.filter(|_| fsr_path && !asked.any()) {
        println!("upscaling      the title's own FidelityFX at the {} scale (VICTORY_FSR_PATH=1)", mode.name());
    }
    if asked.any() {
        println!(
            "upscaling      DLSS {}, frame generation {}{}",
            if available.dlss { "on" } else if asked.dlss { "asked, not available" } else { "off" },
            if available.framegen { "on" } else if asked.framegen { "asked, not available" } else { "off" },
            upscaler.map(|m| format!(", scene at the {} scale ({})", m.name(), m.scale())).unwrap_or_default()
        );
    }
    // A folder in place of the executable: the title's executable in it (reading a folder
    // as a file fails with "Access is denied", which says nothing of the mistake).
    let found = title_executable(exe)?;
    let exe = found.as_path();
    let original = std::fs::read(exe).with_context(|| format!("reading {}", exe.display()))?;
    let mut prepared = victory_loader::prepare(&original)?;
    let hash = prepared.original_hash.to_hex();
    let build = victory_game::identify(&hash);
    match build {
        Some(build) => println!("build          {} ({hash})", build.label),
        None => println!("build          unknown ({hash})"),
    }
    apply_title_patches(&mut prepared, build)?;

    let images = cfg.cache_subdir("images")?;
    victory_hle::modules::d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?);
    let image = victory_loader::load(&prepared, &images)?;
    // The program is mapped from the copy `load` wrote: the file's bytes
    // and their patched copy are not read again, and were held for the
    // whole run (two blocks of 114.7 MB each for the title, in
    // physical memory: run 65's memory map).
    drop(prepared);
    drop(original);
    victory_hle::runtime::set_main_image(image.base());
    victory_hle::runtime::set_image_path(image.base(), exe);
    println!(
        "mapped at      {:#x} (preferred {:#x})",
        image.base(),
        image.info().image_base
    );
    // The descriptor table fills, detoured so the layer is told what each
    // table a draw binds holds (before the title runs: the detour's write
    // over the functions' first bytes is not atomic).
    #[cfg(windows)]
    if let Some(build) = build {
        crate::hooks::descriptor_tables(build, image.base());
    }
    let resolver = HleResolver::new(if strict {
        HostPolicy::none()
    } else {
        HostPolicy::default()
    });
    let wanted = |dll: &str| title_dll(&resolver.host, dll);
    let title_dir = exe.parent().unwrap_or(Path::new("."));
    // A missing manifest leaves id 0 and no storage quota.
    let manifest =
        std::fs::read_to_string(title_dir.join("MicrosoftGame.config")).unwrap_or_default();
    let title = victory_hle::runtime::Title::from_manifest(&manifest);
    let storage = cfg.data_subdir(&format!("{:08X}/storage", title.id))?;
    println!(
        "title          {:08X}, storage {} ({} MB)",
        title.id,
        storage.display(),
        title.storage_bytes >> 20
    );
    // A save the F1 menu staged for import is put in place before the
    // title runs (nothing staged: only where saves live is told).
    if let Some(line) = victory_hle::modules::xgamesave::apply_staged_import(
        &cfg.data_subdir(&format!("{:08X}", title.id))?,
        title_dir,
    ) {
        println!("save           {line}");
    }
    // The console's fixed drives: the package as `G:`, temporary files `T:`.
    victory_hle::modules::files::mount_at('G', title_dir);
    let temp = cfg.data_subdir(&format!("{:08X}/temp", title.id))?;
    victory_hle::modules::files::mount_at('T', &temp);
    victory_hle::runtime::set_title(victory_hle::runtime::Title { storage, ..title });
    victory_hle::console::set(match console {
        Console::SeriesX => victory_hle::console::Console::SeriesX,
        Console::SeriesS => victory_hle::console::Console::SeriesS,
    });
    println!("console        {}", victory_hle::console::current().name());
    let dlls = victory_loader::load_title_dlls(image.info(), title_dir, &images, &wanted)?;
    for (name, dll) in &dlls {
        if name.eq_ignore_ascii_case(victory_hle::modules::ffx::LOADER)
            && let Some(real) = dll.export("ffxDispatch")
        {
            victory_hle::modules::ffx::set_real_dispatch(real);
        }
        println!("title dll      {name} at {:#x}", dll.base());
        victory_hle::runtime::set_image_path(dll.base(), &title_dir.join(name));
    }
    let imported: Vec<&str> = image
        .info()
        .imports
        .iter()
        .map(|m| m.dll.as_str())
        .collect();
    let mapped: Vec<&str> = dlls.iter().map(|(name, _)| name.as_str()).collect();
    let absent = absent_title_dlls(&imported, &mapped, &wanted);
    if !absent.is_empty() {
        let message = format!(
            "{} not in {}, and neither the host nor VIctory provides {}: the package is \
             incomplete; copy every file of the package next to the executable",
            absent.join(", "),
            title_dir.display(),
            if absent.len() == 1 { "it" } else { "them" },
        );
        println!("missing dlls   {message}");
        // None of their imports can be bound, so the title stops at its first
        // call into one (the game, build 1.0.2.1, at +0x2237178 during
        // System Init, #930) with nothing saying why. Stubs only if asked for.
        if execute && matches!(unimplemented, Unimplemented::Trap) {
            anyhow::bail!(
                "the title's own DLLs are missing: {message} (`--unimplemented zero` runs it anyway)"
            );
        }
    }

    let policy = match unimplemented {
        Unimplemented::Trap => UnimplementedPolicy::Trap,
        Unimplemented::Zero => UnimplementedPolicy::ReturnZero,
    };
    let with_dlls = WithTitleDlls {
        inner: &resolver,
        dlls: &dlls,
    };
    // The title's Bink exports go through the movie skipper when
    // VICTORY_SKIP_BINK asks for it (bound as before otherwise); beneath
    // the FidelityFX interposer, which only looks at its own DLL.
    let with_dlls = victory_hle::modules::bink::SkipMovies { inner: &with_dlls };
    // The builder's two methods get wrappers when compacted sizes are
    // answered; every other import binds as before.
    #[cfg(windows)]
    let with_dlls = BuilderWatch(&with_dlls);
    let show = |name: &str, report: BindReport| {
        println!(
            "bound          {name}: {} hle, {} host, {} title, {} missing",
            report.hle,
            report.host,
            report.title,
            report.missing.len()
        );
        for m in &report.missing {
            println!("  missing      {}!{}", m.dll, m.symbol);
        }
    };
    for (name, dll) in &dlls {
        show(name, dll.bind_imports(&with_dlls, policy)?);
    }
    let exe_name = exe.file_name().unwrap_or_default().to_string_lossy();
    // The upscale dispatch is ours (`victory_hle::modules::ffx`); the rest of
    // that DLL is the title's own (ccs03 f41553f).
    struct TakeDispatch<'a>(&'a dyn victory_loader::ImportResolver);
    impl victory_loader::ImportResolver for TakeDispatch<'_> {
        fn resolve(
            &self,
            dll: &str,
            symbol: &victory_pe::ImportSymbol,
        ) -> victory_loader::Resolution {
            let ours = dll.eq_ignore_ascii_case(victory_hle::modules::ffx::LOADER)
                && matches!(symbol, victory_pe::ImportSymbol::Name { name, .. } if name == "ffxDispatch");
            if ours {
                return victory_loader::Resolution::Found {
                    address: victory_hle::modules::ffx::dispatch_address(),
                    provenance: victory_loader::Provenance::Hle,
                };
            }
            self.0.resolve(dll, symbol)
        }
    }
    show(&exe_name, image.bind_imports(&TakeDispatch(&with_dlls), policy)?);
    if !execute {
        println!("not executing (pass --execute to start the title)");
        return Ok(());
    }
    victory_loader::report_crashes();
    victory_loader::log_crashes_to(temp.with_file_name("crashes.log"));
    victory_hle::runtime::use_console_timers();
    #[cfg(feature = "diagnostics")]
    diagnostics(&image, &cfg);
    let late = LateDlls {
        host: resolver.host.clone(),
        title_dir: title_dir.to_owned(),
        cache_dir: images,
        policy,
        mapped: std::sync::Mutex::new(dlls.clone()),
        lock: LoaderLock::default(),
    };
    victory_hle::runtime::set_title_dll_loader(Box::new(move |file| {
        late.load(file, show).map_err(|e| format!("{e:#}"))
    }));
    // The screen stays on while the title runs: the pad's input reaches the
    // title through GameInput's synthetic pad, which the system's own activity
    // timer never counts, so the power plan's display timeout would turn the
    // picture off with the pad still in hand (`VICTORY_KEEP_AWAKE=0`: leave it
    // to the power plan). Held until the title's main thread ends.
    let _awake = if victory_hle::awake::asked() {
        match victory_hle::awake::hold() {
            Some(held) => {
                println!("display        the screen stays on while the title runs");
                Some(held)
            }
            None => {
                println!("display        the screen could not be held on: the power plan's timeouts apply");
                None
            }
        }
    } else {
        println!("display        the power plan's own screen timeout (VICTORY_KEEP_AWAKE=0)");
        None
    };
    // SAFETY: imports are bound; from here on we run title code.
    let main = unsafe { Arc::new(image).spawn_main(dlls)? };
    let code = main
        .join()
        .map_err(|_| anyhow::anyhow!("title main thread panicked"))??;
    println!("title exited with {code}");
    #[cfg(windows)]
    victory_hle::heap_hooks::write_trace();
    Ok(())
}

/// The debugging aids (README): scheduled stack dumps, watched values and
/// memory saved on a crash.
#[cfg(all(windows, feature = "diagnostics"))]
fn diagnostics(image: &victory_loader::LoadedImage, cfg: &victory_core::Config) {
    victory_loader::dump_stacks_on_schedule();
    victory_hle::modules::audio::capture::start();
    watch(image.base(), image.info().size_of_image as usize);
    // Debugging aid: `VICTORY_CRASH_SAVE=<rva>:<len>,...` (hex) writes those
    // title ranges to `crash-<rva>.bin` in the cache dir on a crash.
    let size = image.info().size_of_image as usize;
    let ranges = std::env::var("VICTORY_CRASH_SAVE").unwrap_or_default();
    let hex = |s: &str| usize::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok();
    victory_loader::save_on_crash(
        ranges
            .split(',')
            .filter_map(|r| r.split_once(':'))
            .filter_map(|(rva, len)| Some((hex(rva)?, hex(len)?)))
            .filter(|&(rva, len)| rva.checked_add(len).is_some_and(|end| end <= size))
            .map(|(rva, len)| {
                let file = cfg.cache_dir.join(format!("crash-{rva:x}.bin"));
                (image.base() + rva, len, file)
            })
            .collect(),
    );
}

/// Debugging aid: `VICTORY_WATCH=<rva>,...` (hex) logs the u32 at each
/// title+rva whenever it changes, polled every 5 ms (an engine's state, say).
#[cfg(all(windows, feature = "diagnostics"))]
fn watch(base: usize, size: usize) {
    let Ok(list) = std::env::var("VICTORY_WATCH") else {
        return;
    };
    let rvas: Vec<usize> = list
        .split(',')
        .filter_map(|r| usize::from_str_radix(r.trim().trim_start_matches("0x"), 16).ok())
        .filter(|&rva| rva + 4 <= size)
        .collect();
    std::thread::spawn(move || {
        let mut seen = vec![None; rvas.len()];
        loop {
            for (&rva, seen) in rvas.iter().zip(&mut seen) {
                // SAFETY: four bytes inside the mapped image, checked above.
                let value = unsafe { ((base + rva) as *const u32).read_volatile() };
                if *seen != Some(value) {
                    eprintln!("VIctory: title+{rva:#x} = {value:#x}");
                    *seen = Some(value);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
}

/// DLLs the host or our runtime provide are never taken from the title.
#[cfg(windows)]
fn title_dll(host: &victory_hle::HostPolicy, dll: &str) -> bool {
    !host.allows(dll) && !victory_hle::registry().iter().any(|m| m.serves(dll))
}

/// Binds imports of the title's acceleration-structure builder to the
/// wrappers that answer its compacted-size queries, when they are on.
#[cfg(windows)]
struct BuilderWatch<'a>(&'a dyn victory_loader::ImportResolver);

#[cfg(windows)]
impl victory_loader::ImportResolver for BuilderWatch<'_> {
    fn resolve(&self, dll: &str, symbol: &victory_pe::ImportSymbol) -> victory_loader::Resolution {
        use victory_loader::{Provenance, Resolution};
        let found = self.0.resolve(dll, symbol);
        if let Resolution::Found {
            address,
            provenance: Provenance::Title,
        } = found
            && dll.eq_ignore_ascii_case("XboxBvhBuilder.dll")
            && let victory_pe::ImportSymbol::Name { name, .. } = symbol
            && let Some(wrapper) = victory_hle::dxr::hook(name, address)
        {
            return Resolution::Found {
                address: wrapper,
                provenance: Provenance::Title,
            };
        }
        found
    }
}

/// The DLLs among `imported` (the main image's static imports) that must
/// come from the title's folder (`wanted`) but were not mapped from it:
/// none of their imports can be bound. Each named once, case ignored.
#[cfg(any(windows, test))]
fn absent_title_dlls(
    imported: &[&str],
    mapped: &[&str],
    wanted: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut absent: Vec<String> = Vec::new();
    for &dll in imported {
        let known = |list: &[&str]| list.iter().any(|m| m.eq_ignore_ascii_case(dll));
        if wanted(dll) && !known(mapped) && !absent.iter().any(|a| a.eq_ignore_ascii_case(dll)) {
            absent.push(dll.to_owned());
        }
    }
    absent
}

/// Title DLLs the title loads itself (`LoadLibrary`) that nothing imports,
/// e.g. The title's upscaler behind its FidelityFX loader.
#[cfg(windows)]
struct LateDlls {
    host: victory_hle::HostPolicy,
    title_dir: std::path::PathBuf,
    cache_dir: std::path::PathBuf,
    policy: victory_loader::UnimplementedPolicy,
    /// Every title DLL mapped so far, to bind new ones against.
    mapped: std::sync::Mutex<Vec<(String, victory_loader::LoadedImage)>>,
    lock: LoaderLock,
}

#[cfg(windows)]
impl LateDlls {
    /// Every `LoadLibrary` of the title comes here first. Returns a title
    /// image called `file`, mapping it and the title DLLs it needs first,
    /// binding them and running their `DllMain` on the calling thread, as
    /// the Windows loader would; `None` if `file` is no title image.
    fn load(
        &self,
        file: &str,
        show: impl Fn(&str, victory_loader::BindReport),
    ) -> Result<Option<usize>> {
        self.load_with(
            file,
            |wanted| victory_loader::load_title_dll(file, &self.title_dir, &self.cache_dir, wanted),
            |name, dll, resolver| {
                println!(
                    "title dll      {name} at {:#x} (loaded by the title)",
                    dll.base()
                );
                show(name, dll.bind_imports(resolver, self.policy)?);
                Ok(())
            },
            |_, dll| {
                // SAFETY: bound above, dependencies attached first.
                unsafe { dll.attach() }
            },
        )
    }

    fn load_with(
        &self,
        file: &str,
        map: impl FnOnce(&dyn Fn(&str) -> bool) -> Result<Vec<(String, victory_loader::LoadedImage)>>,
        mut bind: impl FnMut(
            &str,
            &victory_loader::LoadedImage,
            &dyn victory_loader::ImportResolver,
        ) -> Result<()>,
        mut attach: impl FnMut(&str, &victory_loader::LoadedImage) -> Result<()>,
    ) -> Result<Option<usize>> {
        use victory_hle::runtime::{forget_image, image_named, publish_images, stage_image_path};
        // Waits while another thread initialises a DLL; a `DllMain` that
        // loads another DLL re-enters.
        self.lock.hold(|| {
            if let Some(base) = image_named(file) {
                return Ok(Some(base));
            }
            let new = {
                let mut mapped = self.mapped.lock().unwrap_or_else(|e| e.into_inner());
                let wanted = |dll: &str| title_dll(&self.host, dll) && image_named(dll).is_none();
                let new = map(&wanted)?;
                let hle = victory_hle::HleResolver::new(self.host.clone());
                let old = victory_loader::WithTitleDlls {
                    inner: &hle,
                    dlls: &mapped,
                };
                let resolver = victory_loader::WithTitleDlls {
                    inner: &old,
                    dlls: &new,
                };
                // Every import bound before any `DllMain` runs; a failure here
                // is the batch's, and the caller's unwind path unmaps all of it.
                let mut failure = None;
                for (name, dll) in &new {
                    if let Err(e) = bind(name, dll, &resolver) {
                        failure = Some(e.context(format!("binding {name}")));
                        break;
                    }
                    victory_hle::runtime::set_image_path(
                        dll.base(),
                        &self.title_dir.join(name),
                    );
                }
                if failure.is_none() {
                    for (name, dll) in &new {
                        stage_image_path(dll.base(), &self.title_dir.join(name));
                    }
                    // Visible to this thread before their `DllMain`s run (which
                    // may load more), and hidden from other threads until every
                    // `DllMain` in this batch succeeds.
                    mapped.extend(new.iter().cloned());
                }
                (new, failure)
            };
            let (new, failure) = new;
                        if let Some(error) = failure {
                for (_, dll) in new.into_iter().rev() {
                    forget_image(dll.base());
                    // SAFETY: bound, never attached, never published.
                    unsafe { dll.unload() };
                }
                return Err(error);
            }
            if new.is_empty() {
                return Ok(None);
            }
            let failed = new.iter().enumerate().find_map(|(i, (name, dll))| {
                attach(name, dll)
                    .err()
                    .map(|e| (i, e.context(format!("attaching {name}"))))
            });
            let bases: Vec<_> = new.iter().map(|(_, d)| d.base()).collect();
            let Some((i, error)) = failed else {
                publish_images(&bases);
                return Ok(new.last().map(|(_, dll)| dll.base()));
            };
            // As `LoadLibrary` does when a `DllMain` fails: detach what this
            // load attached (the failed one too) and unmap all of it.
            self.mapped
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|(_, d)| !bases.contains(&d.base()));
            for (_, done) in new[..=i].iter().rev() {
                // SAFETY: attached (or failing to) on this thread just now.
                unsafe { done.detach() };
            }
            for (_, dll) in new.into_iter().rev() {
                forget_image(dll.base());
                // SAFETY: detached, and never published to any other thread.
                unsafe { dll.unload() };
            }
            Err(error)
        })
    }
}

/// The Windows loader lock's shape: one thread at a time, re-entered by
/// the thread that holds it.
#[cfg(windows)]
#[derive(Default)]
struct LoaderLock {
    owner: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    free: std::sync::Condvar,
}

#[cfg(windows)]
impl LoaderLock {
    fn hold<T>(&self, f: impl FnOnce() -> T) -> T {
        let me = std::thread::current().id();
        let lock = || self.owner.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut owner = lock();
            while owner.0.is_some_and(|o| o != me) {
                owner = self.free.wait(owner).unwrap_or_else(|e| e.into_inner());
            }
            *owner = (Some(me), owner.1 + 1);
        }
        let result = f();
        let mut owner = lock();
        owner.1 -= 1;
        if owner.1 == 0 {
            owner.0 = None;
            self.free.notify_one();
        }
        result
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier, Mutex};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("victory-late-dll-{tag}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Writes a real PE DLL (a copy of Windows' `version.dll` with a unique
    /// trailing overlay tag so each test DLL gets its own prepared cache file
    /// and its own distinct Windows `HMODULE` / base address).
    fn write_unique_dll(dir: &Path, name: &str, tag: &[u8]) {
        let mut bytes = std::fs::read(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\version.dll"),
        )
        .unwrap();
        bytes.extend_from_slice(tag);
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    fn load_prepared(
        title_dir: &Path,
        cache_dir: &Path,
        name: &str,
    ) -> victory_loader::LoadedImage {
        let original = std::fs::read(title_dir.join(name)).unwrap();
        let prepared = victory_loader::prepare(&original).unwrap();
        victory_loader::load(&prepared, cache_dir).unwrap()
    }

    fn is_module_mapped(base: usize) -> bool {
        const FROM_ADDRESS: u32 = 0x4;
        const UNCHANGED_REFCOUNT: u32 = 0x2;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleExW(
                flags: u32,
                module_name: *const u16,
                module: *mut *mut c_void,
            ) -> i32;
        }
        let mut handle = std::ptr::null_mut();
        // SAFETY: `FROM_ADDRESS | UNCHANGED_REFCOUNT` queries whether `base`
        // currently falls inside a mapped module without mutating refcounts.
        unsafe {
            GetModuleHandleExW(
                FROM_ADDRESS | UNCHANGED_REFCOUNT,
                base as *const u16,
                &mut handle,
            ) != 0
        }
    }

    fn wide_nul(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn late_dlls(title_dir: &Path, cache_dir: &Path) -> Arc<super::LateDlls> {
        let mut host = victory_hle::HostPolicy::default();
        // `System32\version.dll` imports `msvcrt.dll`, which is outside the
        // console's default UCRT allowlist.
        host.allow.push("msvcrt.dll".to_owned());
        Arc::new(super::LateDlls {
            host,
            title_dir: title_dir.to_owned(),
            cache_dir: cache_dir.to_owned(),
            policy: victory_loader::UnimplementedPolicy::ReturnZero,
            mapped: Mutex::new(Vec::new()),
            lock: super::LoaderLock::default(),
        })
    }

    fn cleanup_loaded(late: &super::LateDlls, bases: &[usize]) {
        let mut removed = Vec::new();
        {
            let mut mapped = late.mapped.lock().unwrap();
            let mut i = 0;
            while i < mapped.len() {
                if bases.contains(&mapped[i].1.base()) {
                    removed.push(mapped.remove(i).1);
                } else {
                    i += 1;
                }
            }
        }
        for dll in removed.into_iter().rev() {
            victory_hle::runtime::forget_image(dll.base());
            // SAFETY: test teardown after all observer threads joined.
            unsafe {
                dll.detach();
                dll.unload();
            }
        }
    }

    /// Serialises tests that inspect freed `HMODULE` addresses so a sibling
    /// test cannot remap a freshly-unloaded address before the assertion runs.
    static MODULE_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn late_dll_stays_hidden_from_other_threads_during_attach_and_rolls_back_on_failure() {
        let _serial = MODULE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use victory_hle::modules::kernel::{GetModuleFileNameW, GetModuleHandleW};
        use victory_hle::runtime::{image_named, image_path};

        let title = TempDir::new("fail-title");
        let cache = TempDir::new("fail-cache");
        let dep_name = "late_fail_dep.dll";
        let top_name = "late_fail_top.dll";
        write_unique_dll(title.path(), dep_name, b"late-fail-dep-1");
        write_unique_dll(title.path(), top_name, b"late-fail-top-1");
        let late = late_dlls(title.path(), cache.path());

        let entered = Arc::new(Barrier::new(2));
        let checked = Arc::new(Barrier::new(2));
        let bases = Arc::new(Mutex::new((0usize, 0usize)));

        let observer_entered = entered.clone();
        let observer_checked = checked.clone();
        let observer_bases = bases.clone();
        let observer = std::thread::spawn(move || {
            observer_entered.wait();
            let (dep_base, top_base) = *observer_bases.lock().unwrap();
            let seen = (
                image_named(dep_name),
                image_named(top_name),
                GetModuleHandleW(wide_nul(dep_name).as_ptr()) as usize,
                GetModuleHandleW(wide_nul(top_name).as_ptr()) as usize,
                image_path(dep_base),
                image_path(top_base),
            );
            observer_checked.wait();
            seen
        });

        let title_dir = title.path().to_owned();
        let cache_dir = cache.path().to_owned();
        let outcome = late.load_with(
            top_name,
            |_| {
                let dep = load_prepared(&title_dir, &cache_dir, dep_name);
                let top = load_prepared(&title_dir, &cache_dir, top_name);
                *bases.lock().unwrap() = (dep.base(), top.base());
                Ok(vec![(dep_name.to_owned(), dep), (top_name.to_owned(), top)])
            },
            |_, dll, resolver| {
                dll.bind_imports(resolver, late.policy)?;
                Ok(())
            },
            |name, dll| {
                // SAFETY: bound above; real `version.dll` attach so rollback detach is valid.
                unsafe { dll.attach() }?;
                if name == top_name {
                    // The loading thread itself must still see both DLLs inside `DllMain`.
                    let (dep_base, top_base) = *bases.lock().unwrap();
                    assert_eq!(image_named(dep_name), Some(dep_base));
                    assert_eq!(image_named(top_name), Some(top_base));
                    let mut buf = [0u16; 512];
                    let len = GetModuleFileNameW(
                        dll.base() as *mut c_void,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                    ) as usize;
                    let reported = String::from_utf16_lossy(&buf[..len]);
                    assert!(
                        reported.to_ascii_lowercase().ends_with(top_name),
                        "loading thread should see title path during DllMain, got {reported}"
                    );
                    entered.wait();
                    checked.wait();
                    anyhow::bail!("DllMain returned FALSE");
                }
                Ok(())
            },
        );

        let (other_dep, other_top, other_dep_h, other_top_h, other_dep_path, other_top_path) =
            observer.join().unwrap();
        assert!(outcome.is_err(), "failed attach must propagate error");

        assert_eq!(
            other_dep, None,
            "other thread observed dep before attach finished"
        );
        assert_eq!(
            other_top, None,
            "other thread observed top before attach finished"
        );
        assert_eq!(other_dep_h, 0, "GetModuleHandleW exposed unattached dep");
        assert_eq!(other_top_h, 0, "GetModuleHandleW exposed unattached top");
        assert_eq!(
            other_dep_path, None,
            "image_path exposed unattached dep to other thread"
        );
        assert_eq!(
            other_top_path, None,
            "image_path exposed unattached top to other thread"
        );

        let (dep_base, top_base) = *bases.lock().unwrap();
        assert_eq!(image_named(dep_name), None);
        assert_eq!(image_named(top_name), None);
        assert_eq!(image_path(dep_base), None);
        assert_eq!(image_path(top_base), None);
        assert!(late.mapped.lock().unwrap().is_empty());
        assert_eq!(victory_loader::disable_thread_calls(dep_base), None);
        assert_eq!(victory_loader::disable_thread_calls(top_base), None);
        assert!(
            !is_module_mapped(dep_base),
            "dep must be unmapped after rollback"
        );
        assert!(
            !is_module_mapped(top_base),
            "top must be unmapped after rollback"
        );
    }

    #[test]
    fn late_dll_publishes_to_other_threads_only_after_attach_succeeds() {
        let _serial = MODULE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use victory_hle::modules::kernel::GetModuleHandleW;
        use victory_hle::runtime::image_named;

        let title = TempDir::new("ok-title");
        let cache = TempDir::new("ok-cache");
        let dll_name = "late_ok_pub.dll";
        write_unique_dll(title.path(), dll_name, b"late-ok-pub-1");
        let late = late_dlls(title.path(), cache.path());

        let entered = Arc::new(Barrier::new(2));
        let checked = Arc::new(Barrier::new(2));
        let published = Arc::new(Barrier::new(2));

        let o_entered = entered.clone();
        let o_checked = checked.clone();
        let o_published = published.clone();
        let o_late = late.clone();
        let observer = std::thread::spawn(move || {
            o_entered.wait();
            let during_named = image_named(dll_name);
            let during_handle = GetModuleHandleW(wide_nul(dll_name).as_ptr()) as usize;
            o_checked.wait();
            o_published.wait();
            let after_named = image_named(dll_name);
            let after_handle = GetModuleHandleW(wide_nul(dll_name).as_ptr()) as usize;
            let after_load = o_late.load(dll_name, |_, _| {}).unwrap();
            (
                during_named,
                during_handle,
                after_named,
                after_handle,
                after_load,
            )
        });

        let title_dir = title.path().to_owned();
        let cache_dir = cache.path().to_owned();
        let loaded_base = late
            .load_with(
                dll_name,
                |wanted| victory_loader::load_title_dll(dll_name, &title_dir, &cache_dir, wanted),
                |_, dll, resolver| {
                    dll.bind_imports(resolver, late.policy)?;
                    Ok(())
                },
                |_, dll| {
                    // SAFETY: bound above.
                    unsafe { dll.attach() }?;
                    entered.wait();
                    checked.wait();
                    Ok(())
                },
            )
            .unwrap()
            .expect("title DLL loaded");
        published.wait();

        let (during_named, during_handle, after_named, after_handle, after_load) =
            observer.join().unwrap();
        let mapped_count = late.mapped.lock().unwrap().len();
        cleanup_loaded(&late, &[loaded_base]);

        assert_eq!(
            during_named, None,
            "other thread saw DLL before attach finished"
        );
        assert_eq!(
            during_handle, 0,
            "GetModuleHandleW saw DLL before attach finished"
        );
        assert_eq!(after_named, Some(loaded_base));
        assert_eq!(after_handle, loaded_base);
        assert_eq!(after_load, Some(loaded_base));
        assert_eq!(
            mapped_count, 1,
            "re-loading published DLL must not map a duplicate"
        );
        assert!(late.mapped.lock().unwrap().is_empty());
        assert!(!is_module_mapped(loaded_base));
    }

    #[test]
    fn late_dll_bind_failure_unloads_all_mapped_dlls_and_leaves_no_stale_paths() {
        let _serial = MODULE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use victory_hle::runtime::{image_named, image_path};

        let title = TempDir::new("bind-title");
        let cache = TempDir::new("bind-cache");
        let dep_name = "late_bind_dep.dll";
        let top_name = "late_bind_top.dll";
        write_unique_dll(title.path(), dep_name, b"late-bind-dep-1");
        write_unique_dll(title.path(), top_name, b"late-bind-top-1");
        let late = late_dlls(title.path(), cache.path());

        let title_dir = title.path().to_owned();
        let cache_dir = cache.path().to_owned();
        let mut bases = (0usize, 0usize);
        let outcome = late.load_with(
            top_name,
            |_| {
                let dep = load_prepared(&title_dir, &cache_dir, dep_name);
                let top = load_prepared(&title_dir, &cache_dir, top_name);
                bases = (dep.base(), top.base());
                Ok(vec![(dep_name.to_owned(), dep), (top_name.to_owned(), top)])
            },
            |name, dll, resolver| {
                if name == top_name {
                    anyhow::bail!("simulated bind failure on {name}");
                }
                dll.bind_imports(resolver, late.policy)?;
                Ok(())
            },
            |_, _| panic!("attach must never run after bind failure"),
        );

        assert!(outcome.is_err(), "bind failure must return Err");
        let (dep_base, top_base) = bases;
        assert_eq!(
            image_named(dep_name),
            None,
            "dep path leaked into IMAGE_PATHS after bind failure"
        );
        assert_eq!(image_named(top_name), None);
        assert_eq!(image_path(dep_base), None);
        assert_eq!(image_path(top_base), None);
        assert!(late.mapped.lock().unwrap().is_empty());
        assert_eq!(
            victory_loader::disable_thread_calls(dep_base),
            None,
            "dep stayed in threads::IMAGES"
        );
        assert_eq!(
            victory_loader::disable_thread_calls(top_base),
            None,
            "top stayed in threads::IMAGES"
        );
        assert!(
            !is_module_mapped(dep_base),
            "dep remained mapped after bind failure"
        );
        assert!(
            !is_module_mapped(top_base),
            "top remained mapped after bind failure"
        );
    }

    #[test]
    fn late_dll_reentrant_load_keeps_outer_hidden_and_inner_published_independently() {
        let _serial = MODULE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use victory_hle::runtime::image_named;

        let title = TempDir::new("reent-title");
        let cache = TempDir::new("reent-cache");
        let outer_name = "late_reent_outer.dll";
        let inner_name = "late_reent_inner.dll";
        write_unique_dll(title.path(), outer_name, b"late-reent-outer-1");
        write_unique_dll(title.path(), inner_name, b"late-reent-inner-1");
        let late = late_dlls(title.path(), cache.path());

        let entered = Arc::new(Barrier::new(2));
        let checked = Arc::new(Barrier::new(2));

        let o_entered = entered.clone();
        let o_checked = checked.clone();
        let observer = std::thread::spawn(move || {
            o_entered.wait();
            let during = (image_named(outer_name), image_named(inner_name));
            o_checked.wait();
            during
        });

        let title_dir = title.path().to_owned();
        let cache_dir = cache.path().to_owned();
        let mut outer_base = 0usize;
        let mut inner_base = 0usize;
        let outcome = late.load_with(
            outer_name,
            |wanted| victory_loader::load_title_dll(outer_name, &title_dir, &cache_dir, wanted),
            |_, dll, resolver| {
                dll.bind_imports(resolver, late.policy)?;
                Ok(())
            },
            |_, dll| {
                // SAFETY: bound above.
                unsafe { dll.attach() }?;
                outer_base = dll.base();
                // Re-entrant load of the attaching DLL itself returns the staged base.
                assert_eq!(late.load(outer_name, |_, _| {}).unwrap(), Some(outer_base));
                // Re-entrant load of an independent DLL attaches and publishes it.
                inner_base = late
                    .load(inner_name, |_, _| {})
                    .unwrap()
                    .expect("inner loaded");
                assert_ne!(inner_base, outer_base);
                entered.wait();
                checked.wait();
                anyhow::bail!("outer DllMain returned FALSE");
            },
        );

        let (other_outer, other_inner) = observer.join().unwrap();
        assert!(outcome.is_err());

        let inner_still_visible = image_named(inner_name);
        let outer_after = image_named(outer_name);
        let mapped_bases: Vec<usize> = late
            .mapped
            .lock()
            .unwrap()
            .iter()
            .map(|(_, d)| d.base())
            .collect();
        let outer_still_mapped = is_module_mapped(outer_base);
        let inner_still_mapped = is_module_mapped(inner_base);
        cleanup_loaded(&late, &[inner_base]);

        assert_eq!(
            other_outer, None,
            "other thread saw outer while outer DllMain ran"
        );
        assert_eq!(
            other_inner,
            Some(inner_base),
            "completed inner DLL should be published"
        );
        assert_eq!(outer_after, None, "failed outer DLL must be forgotten");
        assert_eq!(
            inner_still_visible,
            Some(inner_base),
            "inner DLL must stay published after outer rollback"
        );
        assert_eq!(mapped_bases, [inner_base]);
        assert!(
            !outer_still_mapped,
            "outer DLL must be unmapped after rollback"
        );
        assert!(inner_still_mapped, "inner DLL must remain mapped");
    }

    #[test]
    fn loader_lock_is_reentrant_and_exclusive() {
        let lock = Arc::new(super::LoaderLock::default());
        assert_eq!(lock.hold(|| lock.hold(|| 7)), 7);
        let order = Arc::new(Mutex::new(Vec::new()));
        let other = lock.hold(|| {
            let (theirs, their_order) = (lock.clone(), order.clone());
            let other = std::thread::spawn(move || {
                theirs.hold(|| their_order.lock().unwrap().push(2));
            });
            std::thread::sleep(std::time::Duration::from_millis(50));
            order.lock().unwrap().push(1);
            other
        });
        other.join().unwrap();
        assert_eq!(*order.lock().unwrap(), [1, 2]);
    }
}

#[cfg(not(windows))]
pub fn run(_: &Path, _: Unimplemented, _: bool, _: bool, _: Console) -> Result<()> {
    anyhow::bail!("running titles requires Windows")
}

/// Bytes as lower-case hex.
#[cfg(windows)]
fn hex_str(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The known build's code patches (`VICTORY_TITLE_PATCHES=0`: none), then
/// any from `VICTORY_TITLE_PATCH=<rva>:<old hex>:<new hex>,...`. The old
/// bytes must be there (another build is refused), and the patched copy has
/// a file name of its own (ccs03 82270e9).
#[cfg(windows)]
fn apply_title_patches(
    prepared: &mut victory_loader::PreparedImage,
    build: Option<&victory_game::KnownBuild>,
) -> Result<()> {
    let mut patches = Vec::new();
    let mut names = Vec::new();
    if std::env::var("VICTORY_TITLE_PATCHES").as_deref() != Ok("0") {
        for p in build.map_or(&[][..], |b| b.patches) {
            patches.push((p.rva, p.expect.to_vec(), p.write.to_vec()));
            names.push(p.name.to_owned());
        }
    }
    let spec = std::env::var("VICTORY_TITLE_PATCH").unwrap_or_default();
    for one in spec.split(',').filter(|p| !p.trim().is_empty()) {
        let parts: Vec<&str> = one.split(':').collect();
        anyhow::ensure!(
            parts.len() == 3,
            "VICTORY_TITLE_PATCH entry is not <rva>:<old>:<new>: {one}"
        );
        let rva = u32::from_str_radix(parts[0].trim().trim_start_matches("0x"), 16)?;
        patches.push((rva, from_hex(parts[1])?, from_hex(parts[2])?));
        names.push("VICTORY_TITLE_PATCH".to_owned());
    }
    if patches.is_empty() {
        return Ok(());
    }
    prepared.patch(&patches)?;
    for ((rva, old, new), name) in patches.iter().zip(names) {
        println!(
            "title patch    +{rva:#x} {name}: {} -> {}",
            hex_str(old),
            hex_str(new)
        );
    }
    Ok(())
}

/// Bytes from hex digits.
#[cfg(windows)]
fn from_hex(s: &str) -> Result<Vec<u8>> {
    let s = s.trim();
    anyhow::ensure!(s.len().is_multiple_of(2), "odd hex length: {s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(anyhow::Error::from))
        .collect()
}

/// The title's executable: the file given, or the one executable in the
/// folder given (reading a folder as a file fails with "Access is denied",
/// which says nothing of the mistake).
fn title_executable(given: &Path) -> Result<std::path::PathBuf> {
    if !given.is_dir() {
        anyhow::ensure!(
            given.exists(),
            "{} does not exist: give the title's executable, or the folder it is in",
            given.display()
        );
        return Ok(given.to_path_buf());
    }
    let mut exes: Vec<std::path::PathBuf> = std::fs::read_dir(given)
        .with_context(|| format!("listing {}", given.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
        .collect();
    exes.sort();
    let game = |p: &std::path::PathBuf| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("game"))
    };
    if exes.len() > 1 && exes.iter().filter(|p| game(p)).count() == 1 {
        exes.retain(game);
    }
    match exes.as_slice() {
        [one] => Ok(one.clone()),
        [] => anyhow::bail!(
            "{} is a folder with no executable in it: give the title's executable, or the folder it is in",
            given.display()
        ),
        _ => anyhow::bail!(
            "{} is a folder with {} executables in it: give the title's own",
            given.display(),
            exes.len()
        ),
    }
}

/// The scene scale to patch the title's FidelityFX path in at, if at all, and
/// what to say of a change to what was asked.
#[cfg(windows)]
fn upscaler_mode(
    wanted: bool,
    dlss_available: bool,
    series_s: bool,
    asked: victory_hle::streamline::Mode,
) -> (Option<victory_hle::streamline::Mode>, Option<&'static str>) {
    use victory_hle::streamline::Mode;
    match (wanted, dlss_available, series_s) {
        (false, _, _) => (None, None),
        (true, true, _) => (Some(asked), None),
        (true, false, false) => (
            None,
            Some(
                "the title's FidelityFX path is left out: without DLSS the title's own FidelityFX upscales, which takes the Series S sizes only (1920x1080 out), and at this output the title stops at its first upscaling; frame generation and VICTORY_FSR_PATH need DLSS on Series X",
            ),
        ),
        (true, false, true) if matches!(asked, Mode::Dlaa | Mode::Quality) => (Some(asked), None),
        (true, false, true) => (
            Some(Mode::Quality),
            Some(
                "scene at 1280x720 (quality): without DLSS the title's own FidelityFX upscales, which takes 1280x720 or 1920x1080 in only",
            ),
        ),
    }
}
