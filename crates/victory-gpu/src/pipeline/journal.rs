//! Notes which host pipeline was being made when a run ended, so that the
//! one that ended it is refused from then on.
//!
//! A driver may end the process while it compiles: `vkCreate*Pipelines`
//! under Wine exits 3, and no handler of ours runs. What was being made is
//! then known only to a note written before the call and removed after it.
//! At the next start the notes left behind name it:
//!
//! - one note: that pipeline is what ended the run. It is listed in
//!   `crashed.txt` and refused from then on — its draws and dispatches are
//!   dropped like those of any refused pipeline's — so the title starts.
//! - several notes: the pipelines were being made together. They are listed
//!   in `suspects.txt` and not refused, but each is made alone from then on
//!   (the others wait), so a run that ends again leaves one note and names
//!   the one that ended it.
//!
//! `crashed.txt` begins with the translator that wrote it. Under another
//! translator the pipelines it lists are suspects instead of refused: a
//! shader that ended a run as one DXIL may be fine as another. A line taken
//! out of either list is tried again.
//!
//! `VICTORY_PIPELINE_JOURNAL=1`: keep the journal (off otherwise: it is a
//! note file written for every pipeline a title makes).

#![allow(clippy::module_name_repetitions)]

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// The folder the journal keeps its notes and lists in.
static DIR: OnceLock<PathBuf> = OnceLock::new();

/// The journal, once the folder is known.
static JOURNAL: OnceLock<Option<Journal>> = OnceLock::new();

/// Set when the run is over: notes written from then on are only taken away.
static ENDING: AtomicBool = AtomicBool::new(false);

/// The first line of `crashed.txt`.
const TRANSLATOR: &str = "# translator ";

/// Keeps the journal in `dir` (a folder of the cache) from now on.
pub(crate) fn use_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

/// The journal, if `VICTORY_PIPELINE_JOURNAL` asked for it and a folder is
/// known.
fn journal() -> Option<&'static Journal> {
    JOURNAL
        .get_or_init(|| {
            if !crate::switch::on("VICTORY_PIPELINE_JOURNAL") {
                return None;
            }
            let Some(dir) = DIR.get() else {
                tracing::warn!("VICTORY_PIPELINE_JOURNAL: no cache folder; journal off");
                return None;
            };
            Journal::open(dir.clone(), env!("VICTORY_TRANSLATOR"), process_running)
        })
        .as_ref()
}

/// Whether the process `pid` is running: a crash leaves its notes behind, a
/// run still going must keep them.
#[cfg(windows)]
fn process_running(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    if pid == 0 {
        return false;
    }
    // SAFETY: the handle is closed below, whatever the calls answer.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        ok && code == STILL_ACTIVE as u32
    }
}

#[cfg(not(windows))]
fn process_running(_pid: u32) -> bool {
    false
}

/// A list file as keys: one per line, blank lines and `#` notes skipped.
fn read_list(path: &Path) -> HashSet<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashSet::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// Writes `keys` to `path`, sorted, one per line.
fn write_list(path: &Path, keys: &HashSet<String>) {
    let mut sorted: Vec<&String> = keys.iter().collect();
    sorted.sort();
    let mut text = String::new();
    for key in sorted {
        text.push_str(key);
        text.push('\n');
    }
    if let Err(e) = std::fs::write(path, text) {
        tracing::warn!(error = %e, path = %path.display(), "pipeline journal list not saved");
    }
}

/// A detail as a file name: no character a folder refuses, no `@` (the notes
/// are read by splitting on it).
fn safe(detail: &str) -> String {
    let mut out = String::with_capacity(detail.len());
    for c in detail.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '+' | '.' | '(' | ')' | ',' | ':') {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push('-');
    }
    out
}

/// The process id in a note's name (`<key>@<detail>@<pid>-<n>`).
fn pid_of(name: &str) -> Option<u32> {
    let rest = name.rsplit_once('@')?.1;
    rest.split_once('-')?.0.parse().ok()
}

/// One run's view of the journal.
struct Journal {
    pending: PathBuf,
    suspects_file: PathBuf,
    crashed: HashSet<String>,
    /// Keys already logged as skipped, so a title's thousands of draws with
    /// one refused pipeline are one line.
    logged: Mutex<HashSet<String>>,
    suspects: Mutex<HashSet<String>>,
    /// Taken alone by a suspect, shared by everyone else: a suspect is made
    /// with no other pipeline being made.
    gate: RwLock<()>,
    next: AtomicU64,
}

impl Journal {
    /// Reads the notes and lists in `dir` and settles what they say.
    /// `running` says whether a note's process is still going.
    fn open(dir: PathBuf, translator: &str, running: impl Fn(u32) -> bool) -> Option<Journal> {
        let pending = dir.join("pending");
        if let Err(e) = std::fs::create_dir_all(&pending) {
            tracing::warn!(error = %e, path = %dir.display(), "VICTORY_PIPELINE_JOURNAL: no folder; journal off");
            return None;
        }
        let crashed_file = dir.join("crashed.txt");
        let suspects_file = dir.join("suspects.txt");
        let mut crashed = read_list(&crashed_file);
        let mut suspects = read_list(&suspects_file);
        // A list written by another translator says nothing about this one.
        let listed = std::fs::read_to_string(&crashed_file)
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.trim().strip_prefix(TRANSLATOR).map(str::trim).map(str::to_owned))
            });
        if listed.as_deref() != Some(translator) && !crashed.is_empty() {
            tracing::info!(
                listed = listed.as_deref().unwrap_or("nothing"),
                "these host pipelines ended a run under another translator: each is tried again, alone"
            );
            suspects.extend(crashed.drain());
        }
        // Notes left by runs that ended while a pipeline was being made.
        let mut seen: HashSet<String> = HashSet::new();
        let mut single: Vec<(String, String)> = Vec::new();
        // What was being made, for the notes that say (a `#` line above a key).
        let mut details: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let mut together: Vec<String> = Vec::new();
        let entries = std::fs::read_dir(&pending).ok().into_iter().flatten().flatten();
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(pid) = pid_of(&name)
                && pid != std::process::id()
                && running(pid)
            {
                continue;
            }
            let _ = std::fs::remove_file(entry.path());
            let parts: Vec<&str> = name.split('@').collect();
            let Some(key) = parts.first().filter(|key| !key.is_empty()) else {
                continue;
            };
            let key = (*key).to_owned();
            if crashed.contains(&key) || !seen.insert(key.clone()) {
                continue;
            }
            if parts.len() == 3 {
                single.push((key, parts[1].replace('+', " + ")));
            } else {
                together.push(key);
            }
        }
        match (single.len(), together.len()) {
            (1, 0) => {
                let (key, detail) = single.remove(0);
                tracing::warn!(
                    detail = %detail,
                    "the last run ended while creating this host pipeline; it is refused from now on, and its draws and dispatches are dropped"
                );
                suspects.remove(&key);
                details.insert(key.clone(), detail);
                crashed.insert(key);
            }
            (0, 0) => {}
            (0, many) => {
                tracing::warn!(
                    count = many,
                    "the last run ended while creating these host pipelines together; each is created alone from now on until it succeeds"
                );
                suspects.extend(together);
            }
            (one, many) => {
                tracing::warn!(
                    single = one,
                    together = many,
                    "the last run ended while creating these host pipelines; each is created alone from now on until it succeeds"
                );
                suspects.extend(single.into_iter().map(|(key, _)| key));
                suspects.extend(together);
            }
        }
        // The file always names the translator that wrote it.
        let mut text = format!("{TRANSLATOR}{translator}\n");
        let mut sorted: Vec<&String> = crashed.iter().collect();
        sorted.sort();
        for key in sorted {
            if let Some(detail) = details.get(key) {
                text.push_str("# ");
                text.push_str(detail);
                text.push('\n');
            }
            text.push_str(key);
            text.push('\n');
        }
        if let Err(e) = std::fs::write(&crashed_file, text) {
            tracing::warn!(error = %e, "pipeline journal list not saved");
        }
        write_list(&suspects_file, &suspects);
        tracing::info!(
            refused = crashed.len(),
            suspects = suspects.len(),
            path = %crashed_file.display(),
            "pipeline journal on"
        );
        if !crashed.is_empty() {
            tracing::warn!(
                "these host pipelines are refused (they ended earlier runs): every draw and dispatch that uses one is dropped; each is logged once when first skipped"
            );
        }
        Some(Journal {
            pending,
            suspects_file,
            crashed,
            logged: Mutex::new(HashSet::new()),
            suspects: Mutex::new(suspects),
            gate: RwLock::new(()),
            next: AtomicU64::new(0),
        })
    }

    /// Notes that `key` is about to be made, or `None` when an earlier run
    /// ended while it was. The note is taken away when the pipeline is in
    /// hand.
    fn enter(&self, key: &str, detail: &str) -> Option<Pending<'_>> {
        if self.crashed.contains(key) {
            let first = self.logged.lock().map(|mut logged| logged.insert(key.to_owned())).unwrap_or(false);
            if first {
                tracing::warn!(key, detail, "host pipeline skipped: creating it ended an earlier run");
            }
            return None;
        }
        let suspect = self.suspects.lock().map(|suspects| suspects.contains(key)).unwrap_or(false);
        // A suspect is made with nothing else being made; everyone else
        // shares the gate.
        let gate = if suspect {
            self.gate.write().ok().map(Gate::Alone)
        } else {
            self.gate.read().ok().map(Gate::Shared)
        };
        let path = self.pending.join(format!(
            "{key}@{detail}@{pid}-{n}",
            pid = std::process::id(),
            n = self.next.fetch_add(1, Ordering::Relaxed)
        ));
        let note = match std::fs::write(&path, detail) {
            Ok(()) => Some(path),
            Err(e) => {
                tracing::warn!(error = %e, key, "pipeline journal note not written");
                None
            }
        };
        Some(Pending {
            note,
            cleared: suspect.then(|| (self, key.to_owned())),
            _gate: gate,
        })
    }

    /// Takes `key` out of the suspects: it has been made without ending the
    /// run.
    fn clear(&self, key: &str) {
        let Ok(mut suspects) = self.suspects.lock() else {
            return;
        };
        if suspects.remove(key) {
            write_list(&self.suspects_file, &suspects);
        }
    }

    /// Takes away every note this process left.
    fn end(&self) {
        let ours = format!("@{}-", std::process::id());
        let entries = std::fs::read_dir(&self.pending).ok().into_iter().flatten().flatten();
        for entry in entries {
            if entry.file_name().to_string_lossy().contains(&ours) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// What a note holds while its pipeline is being made: alone for a suspect,
/// beside everyone else otherwise.
enum Gate<'a> {
    Shared(#[allow(dead_code)] RwLockReadGuard<'a, ()>),
    Alone(#[allow(dead_code)] RwLockWriteGuard<'a, ()>),
}

/// The note of one pipeline being made. Dropped when it is in hand: the note
/// is taken away, and a suspect that made it leaves the list.
pub(crate) struct Pending<'a> {
    note: Option<PathBuf>,
    cleared: Option<(&'a Journal, String)>,
    _gate: Option<Gate<'a>>,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if let Some(note) = self.note.take() {
            let _ = std::fs::remove_file(note);
        }
        if let Some((journal, key)) = &self.cleared {
            journal.clear(key);
        }
    }
}

/// Notes that the pipeline named `key` is about to be made, or `None` when an
/// earlier run ended while it was: the caller then skips the pipeline
/// altogether, as it would one the host refused.
pub(crate) fn enter(key: &str, detail: &str) -> Option<Pending<'static>> {
    if ENDING.load(Ordering::Relaxed) {
        return Some(Pending {
            note: None,
            cleared: None,
            _gate: None,
        });
    }
    match journal() {
        Some(journal) => journal.enter(key, &safe(detail)),
        None => Some(Pending {
            note: None,
            cleared: None,
            _gate: None,
        }),
    }
}

/// The run is over: notes left from here on would read as a crash. (Called
/// where the pipeline cache is saved, at the end of a title's run.)
pub(crate) fn ending() {
    ENDING.store(true, Ordering::Relaxed);
    if let Some(journal) = journal() {
        journal.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    /// A folder of its own for one test, removed when the test is done.
    struct Dir(PathBuf);

    impl Dir {
        fn new() -> Dir {
            static N: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "victory-journal-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("a folder for the journal");
            Dir(path)
        }

        /// A note as a run that ended would have left it.
        fn note(&self, name: &str) {
            let pending = self.0.join("pending");
            std::fs::create_dir_all(&pending).expect("the notes folder");
            std::fs::write(pending.join(name), "note").expect("a note");
        }

        fn notes(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.0.join("pending"))
                .map(|dir| dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            names.sort();
            names
        }

        fn list(&self, name: &str) -> String {
            std::fs::read_to_string(self.0.join(name)).unwrap_or_default()
        }

        fn open(&self) -> Option<Journal> {
            Journal::open(self.0.clone(), "one", |_| false)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A note whose process is gone.
    const DEAD: u32 = 4;

    #[test]
    fn a_note_left_by_a_crash_refuses_that_pipeline_from_then_on() {
        let dir = Dir::new();
        dir.note(&format!("aaa@compute@{DEAD}-1"));
        let journal = dir.open().expect("a journal");
        assert!(journal.enter("aaa", "compute").is_none(), "a pipeline that ended a run is refused");
        let listed = dir.list("crashed.txt");
        assert!(listed.contains("aaa"), "{listed:?} names the pipeline");
        assert!(listed.starts_with(TRANSLATOR), "{listed:?} names the translator first");
        assert!(listed.contains("# compute"), "{listed:?} says what was being made");
        assert!(journal.enter("bbb", "compute").is_some(), "another pipeline is made as before");
    }

    #[test]
    fn a_note_of_a_pipeline_that_is_still_running_is_left_alone() {
        let dir = Dir::new();
        dir.note(&format!("bbb@compute@{DEAD}-1"));
        let journal = Journal::open(dir.0.clone(), "one", |_| true).expect("a journal");
        assert!(journal.enter("bbb", "compute").is_some(), "a run still going is not a crash");
        assert_eq!(dir.notes().len(), 1, "its note stays for the run that wrote it");
        assert!(!dir.list("crashed.txt").contains("bbb"), "and it is not refused");
    }

    #[test]
    fn notes_from_pipelines_made_together_are_suspects_until_one_ends_a_run() {
        let dir = Dir::new();
        dir.note(&format!("ccc@graphics@{DEAD}-1"));
        dir.note(&format!("ddd@graphics@{DEAD}-2"));
        let journal = dir.open().expect("a journal");
        let suspects = dir.list("suspects.txt");
        assert!(suspects.contains("ccc") && suspects.contains("ddd"), "{suspects:?}");
        assert!(!dir.list("crashed.txt").contains("ccc"), "neither is refused");
        assert!(journal.enter("ccc", "graphics").is_some(), "a suspect is still made");
        assert_eq!(dir.notes().len(), 0, "its note is taken away when it is made");
    }

    #[test]
    fn a_suspect_that_is_made_leaves_the_list() {
        let dir = Dir::new();
        dir.note(&format!("eee@compute@{DEAD}-1"));
        dir.note(&format!("fff@compute@{DEAD}-2"));
        let journal = dir.open().expect("a journal");
        drop(journal.enter("eee", "compute"));
        let suspects = dir.list("suspects.txt");
        assert!(!suspects.contains("eee"), "{suspects:?} no longer names what was made");
        assert!(suspects.contains("fff"), "{suspects:?} still names the other");
    }

    #[test]
    fn a_crashed_pipeline_is_listed_with_its_stages_and_sizes() {
        let dir = Dir::new();
        dir.note(&format!("ggg@compute+2232@{DEAD}-1"));
        dir.open().expect("a journal");
        assert!(dir.list("crashed.txt").contains("# compute + 2232"), "{:?}", dir.list("crashed.txt"));
    }

    #[test]
    fn a_pipeline_that_crashed_under_another_translator_is_tried_again_alone() {
        let dir = Dir::new();
        std::fs::write(dir.0.join("crashed.txt"), format!("{TRANSLATOR}other\nhhh\n")).expect("a list");
        let journal = dir.open().expect("a journal");
        assert!(dir.list("suspects.txt").contains("hhh"), "tried again, alone");
        assert!(journal.enter("hhh", "compute").is_some(), "not refused");
    }

    #[test]
    fn a_pipeline_that_crashed_under_this_translator_stays_refused() {
        let dir = Dir::new();
        std::fs::write(dir.0.join("crashed.txt"), format!("{TRANSLATOR}one\niii\n")).expect("a list");
        let journal = dir.open().expect("a journal");
        assert!(journal.enter("iii", "compute").is_none());
    }

    #[test]
    fn a_list_without_its_translator_line_is_tried_again() {
        let dir = Dir::new();
        std::fs::write(dir.0.join("crashed.txt"), "jjj\n").expect("a list");
        let journal = dir.open().expect("a journal");
        assert!(journal.enter("jjj", "compute").is_some(), "a list of unknown origin is not trusted");
    }

    #[test]
    fn a_line_removed_from_the_list_is_tried_again() {
        let dir = Dir::new();
        dir.note(&format!("kkk@compute@{DEAD}-1"));
        drop(dir.open().expect("a journal"));
        assert!(dir.list("crashed.txt").contains("kkk"));
        let text = dir.list("crashed.txt").replace("kkk\n", "");
        std::fs::write(dir.0.join("crashed.txt"), text).expect("the list without it");
        let journal = dir.open().expect("a journal");
        assert!(journal.enter("kkk", "compute").is_some(), "taken out of the list, it is made again");
    }

    #[test]
    fn the_process_check_knows_this_process() {
        assert!(process_running(std::process::id()), "the run itself is running");
        assert!(!process_running(0), "no process is 0");
    }

    #[test]
    fn a_note_is_taken_away_when_the_pipeline_is_made() {
        let dir = Dir::new();
        let journal = dir.open().expect("a journal");
        drop(journal.enter("lll", "compute"));
        assert_eq!(dir.notes().len(), 0, "nothing is left behind");
        assert!(!dir.list("crashed.txt").contains("lll"));
    }

    #[test]
    fn the_end_of_a_run_takes_away_the_notes_it_left() {
        let dir = Dir::new();
        let journal = dir.open().expect("a journal");
        let _held = journal.enter("mmm", "compute").expect("a note");
        journal.end();
        assert_eq!(dir.notes().len(), 0, "the run's own notes go with it");
        assert!(dir.list("crashed.txt").is_empty() || !dir.list("crashed.txt").contains("mmm"));
    }

    #[test]
    fn a_detail_with_awkward_characters_still_makes_a_note() {
        let dir = Dir::new();
        let journal = dir.open().expect("a journal");
        let note = journal.enter("nnn", &safe("graphics \"1\" | 2")).expect("a note");
        assert_eq!(dir.notes().len(), 1);
        assert!(!dir.notes()[0].contains('"'), "{:?} is a name a folder takes", dir.notes());
        drop(note);
        assert_eq!(dir.notes().len(), 0);
    }

    #[test]
    fn the_crashed_file_keeps_naming_its_translator() {
        let dir = Dir::new();
        dir.note(&format!("ooo@compute@{DEAD}-1"));
        let journal = dir.open().expect("a journal");
        assert!(journal.enter("ooo", "compute").is_none());
        let listed = dir.list("crashed.txt");
        assert_eq!(listed.lines().next(), Some(format!("{TRANSLATOR}one").as_str()), "{listed:?}");
    }
}
