//! Host descriptor heaps behind the title's shader-visible heaps (decision
//! 0007, step 3). Translated shaders index the heaps directly at the
//! title's descriptor positions, so each host heap keeps the title heap's
//! order: slot `i` is made from what the title wrote at slot `i`, when it
//! writes it (view creation and descriptor copies) and again when a draw
//! reads it through a table and finds the slot changed.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::slots::DynamicSlots;
use super::{VIEW_TAG, View, view_at};
use crate::host::host;

/// The stride words occupy the start of the upload buffer. Then the places of
/// the title's view slots, one dword each, at dword `SLOT_STRIDES_COUNT` of
/// that table (`victory_shader::emit::set_view_remap` reads place `i` there);
/// the aligned tail after them is bound as its own root SRV when a shader
/// reads guest view addresses.
pub(crate) const PLACES_OFFSET: u64 = victory_shader::emit::SLOT_STRIDES_COUNT as u64 * 4;
/// The places table is given the whole strides region's size, so a heap with
/// every slot of the title's has room there.
pub(crate) const VIEW_ADDRESSES_OFFSET: u64 = PLACES_OFFSET + victory_shader::emit::SLOT_STRIDES_COUNT as u64 * 4;

/// Title slots kept one to one in a capped view heap ([`Places`]); every place
/// from there to the dynamic slots is the pool's. In its world the title keeps
/// 400,000 to 570,000 views past this at once and turns over some 130,000 a
/// second (a pool of 65,536 ran out 33 s in).
const AS_IS: u32 = 1 << 16;

/// Whether a capped view heap places the title's slots through a table
/// ([`Places`]; `VICTORY_VIEW_REMAP=0`: slots past what fits read null, as
/// before). On by default: without it a title with more slots than the host's
/// heap holds reads the null slot for every one past the fit.
fn view_remap_on() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_VIEW_REMAP") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_VIEW_REMAP").is_none_or(|v| v != "0"))
}

/// Bound dynamic raw views to their host buffer. Set VICTORY_RAW_VIEW_CLAMP=0
/// to use the requested range without querying the host width. From
/// fxceless/victory-fork pull request 1266 by lichenlang89 (dd5e8c9e), as
/// carried in CuteBooty/victory-8gb.
fn raw_view_clamp() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RAW_VIEW_CLAMP").is_none_or(|v| v != "0"))
}

/// A set of a heap's slots, a bit for each: no lock (a pass that went through
/// a set of 70,000 under its lock kept everyone who writes slots waiting for
/// 5 ms of a frame, timeline thin-6).
pub(super) struct Slots(Vec<std::sync::atomic::AtomicU64>);

impl Slots {
    fn new(count: usize) -> Self {
        let mut bits = Vec::new();
        bits.resize_with(count.div_ceil(64), Default::default);
        Slots(bits)
    }

    fn put(&self, slot: u32) {
        if let Some(bits) = self.0.get(slot as usize / 64) {
            let bit = 1u64 << (slot % 64);
            if bits.load(std::sync::atomic::Ordering::Acquire) & bit == 0 {
                bits.fetch_or(bit, std::sync::atomic::Ordering::AcqRel);
            }
        }
    }

    fn contains(&self, slot: u32) -> bool {
        self.0.get(slot as usize / 64).is_some_and(|bits| {
            bits.load(Ordering::Acquire) & (1 << (slot % 64)) != 0
        })
    }

    /// Whether it was there.
    fn remove(&self, slot: u32) -> bool {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        let bit = 1 << (slot % 64);
        self.0.get(slot as usize / 64).is_some_and(|bits| {
            bits.load(Acquire) & bit != 0 && bits.fetch_and(!bit, AcqRel) & bit != 0
        })
    }

    fn of(n: usize, mut bits: u64, out: &mut Vec<u32>, which: &impl Fn(u32) -> bool) {
        while bits != 0 {
            let slot = n as u32 * 64 + bits.trailing_zeros();
            bits &= bits - 1;
            if which(slot) {
                out.push(slot);
            }
        }
    }

    /// Those selected by the word mask and predicate, in slot order.
    fn selected(&self, mask: u64, which: impl Fn(u32) -> bool) -> Vec<u32> {
        let mut out = Vec::new();
        for (n, bits) in self.0.iter().enumerate() {
            Self::of(n, bits.load(std::sync::atomic::Ordering::Acquire) & mask, &mut out, &which);
        }
        out
    }

    fn partition(&self, part: u32, parts: u32) -> Vec<u32> {
        if parts.is_power_of_two() && parts <= 64 && part < parts {
            // The same positions belong to this partition in every 64-slot word.
            let mask = (part..64).step_by(parts as usize).fold(0, |bits, i| bits | (1u64 << i));
            return self.selected(mask, |_| true);
        }
        self.selected(u64::MAX, |slot| slot % parts == part)
    }

    fn all(&self, which: impl Fn(u32) -> bool) -> Vec<u32> {
        self.selected(u64::MAX, which)
    }

    /// All of them, and none is left.
    fn take(&self) -> Vec<u32> {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        let mut out = Vec::new();
        for (n, bits) in self.0.iter().enumerate() {
            if bits.load(Acquire) != 0 {
                Self::of(n, bits.swap(0, AcqRel), &mut out, &|_| true);
            }
        }
        out
    }
}

/// The record each slot of a heap was last made from, and a lock for every
/// few hundredth of the slots: whoever makes a slot holds its lock, and no
/// other.
///
/// One lock for the heap was what everything of a frame waited for once the
/// lists were translated by threads of ours: half of what those did, two
/// thirds of the heaps' records and half of the pass over the buffer views
/// (profile thin-2).
pub(super) struct Made {
    keys: Vec<std::sync::atomic::AtomicU64>,
    locks: [Mutex<()>; Self::LOCKS],
}

impl Made {
    const LOCKS: usize = 512;

    fn new(count: usize) -> Self {
        let mut keys = Vec::new();
        keys.resize_with(count, Default::default);
        Made { keys, locks: [const { Mutex::new(()) }; Self::LOCKS] }
    }

    /// The lock slot `index` is made under. Neighbours have different ones.
    fn lock(&self, index: u32) -> std::sync::MutexGuard<'_, ()> {
        self.locks[index as usize % Self::LOCKS].lock().unwrap_or_else(|e| e.into_inner())
    }

    /// [`Made::lock`] if no other thread holds it now; `None` if one does.
    fn try_lock(&self, index: u32) -> Option<std::sync::MutexGuard<'_, ()>> {
        match self.locks[index as usize % Self::LOCKS].try_lock() {
            Ok(guard) => Some(guard),
            Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    fn get(&self, index: u32) -> Option<u64> {
        Some(self.keys.get(index as usize)?.load(std::sync::atomic::Ordering::Acquire))
    }

    /// Under the slot's lock.
    fn set(&self, index: u32, key: u64) {
        if let Some(k) = self.keys.get(index as usize) {
            k.store(key, std::sync::atomic::Ordering::Release);
        }
    }
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) struct HostHeap {
    /// Identity of this host heap instance, checked by [`release`] so a stale
    /// list resetting after a title heap was replaced at the same address does
    /// not free slots belonging to the new heap.
    pub(super) id: u64,
    pub(crate) buffer_sweep: Mutex<crate::draw::BufferSweep>,
    pub(crate) buffer_frame: std::sync::atomic::AtomicU64,
    pub(crate) heap: ID3D12DescriptorHeap,
    pub(super) cpu: usize,
    pub(super) gpu: u64,
    pub(super) step: u32,
    /// Slots mirroring the title's; view heaps have `dynamic` more.
    pub(super) count: u32,
    /// Dynamic slots past `count`: [`DYNAMIC`] in view heaps, none in
    /// sampler heaps. (Upstream falls back to 2^16 on a capped host heap;
    /// ours keeps 2^18 there: 2^16 and 2^17 both ran out in this title.)
    pub(super) dynamic: u32,
    pub(super) sampler: bool,
    /// Where the raw twins of the title's slots start
    /// (`victory_shader::emit::raw_views`; 0: there are none), and which of
    /// them are not null.
    pub(super) raw: u32,
    pub(super) twins: Vec<std::sync::atomic::AtomicBool>,
    /// When each slot was written last (with `crate::book`; else empty).
    #[cfg(feature = "diagnostics")]
    pub(super) written: Vec<std::sync::atomic::AtomicU32>,
    /// The record (view index and generation) each slot was last made from.
    pub(super) made: Made,
    /// The same for a slot whose descriptor is made and stays (else 0): what
    /// [`HostHeap::mirror`] asks first, without the lock. Changed under it.
    pub(super) quick: Vec<std::sync::atomic::AtomicU64>,
    /// The records of the title's heap as the pass over records copied in
    /// as bytes last saw them ([`Copied::changes`]). Made on first
    /// use.
    pub(super) copied: Mutex<Vec<u8>>,
    /// New ones of them that wait for a draw ([`HostHeap::copied_wait`]),
    /// by the frame they were found in.
    pub(super) waiting: Mutex<std::collections::VecDeque<(u64, Vec<u32>)>>,
    /// The slots made from a texture whose memory was found away, with what
    /// they were made from and when that was
    /// ([`HostHeap::texture_slot_gone`]).
    pub(super) away: Mutex<std::collections::HashMap<u32, (u64, u64)>>,
    /// The slots [`HostHeap::texture_slot_gone`] gave up as streamed out
    /// (shown the neutral texture), until their memory is noted as mapped
    /// again: then they go first in the queue ([`HostHeap::texture_slots_remapped`]).
    pub(super) gone_slots: Mutex<std::collections::HashSet<u32>>,
    /// The host resource each slot views, held while the slot does: shaders
    /// index heaps directly, so a slot the title has not rewritten since it
    /// released the resource may still be read, and a freed host resource
    /// read there is a GPU page fault (the console reads stale memory).
    ///
    /// A lock for each slot: one for the heap was what the recording threads
    /// waited for most (5.6 % of their time, profile waits-1: each descriptor
    /// made for a draw takes it, and lets go of what the slot held under it).
    pub(super) kept: Box<[Mutex<Option<ID3D12Resource>>]>,
    /// Two-level 64-bit bitmap allocator for dynamic slots (taken by lists
    /// not yet reset), with its next-fit cursor and `too_long` watermark.
    pub(super) next: Mutex<DynamicSlots>,
    /// How many dynamic slots are free (mirrored from `next` under its lock
    /// so lock-free readers and tests can observe it without locking).
    pub(super) free: std::sync::atomic::AtomicU32,
    /// View heaps: the bytes per element of the buffer view at each title
    /// slot, for shaders that pick a buffer by an index they compute
    /// (`victory_shader::emit::SLOT_STRIDES`): an upload buffer of
    /// `SLOT_STRIDES_COUNT` dwords followed by the guest view addresses,
    /// its GPU address and its mapping.
    pub(super) strides: Option<(ID3D12Resource, u64, usize)>,
    pub(super) strides_wb: bool,
    /// Where the title's view slots lie in this heap, when it holds fewer than
    /// the title has ([`Places`]; else slot `i` is place `i`).
    pub(super) places: Option<Places>,
    /// Title slots with a nonzero guest address, including views whose
    /// physical host descriptor is deferred. Used to clear overwritten slots.
    pub(super) addressed: Slots,
    /// Title slots holding buffer views. Such a view gets its host slot
    /// (and its memory a host copy) only when something reads it: a draw
    /// through a table, or [`HostHeap::buffer_slots`] for shaders that pick
    /// buffers from the whole heap.
    pub(super) buffers: Slots,
    /// Of those and of the slots that left the set: the ones written since
    /// [`HostHeap::buffer_changes`] last took them.
    pub(super) changed: Slots,
    /// Title slots holding a view of a texture the title may fill itself (a
    /// placed texture, a texture object), with the frame from which they
    /// are due: such a texture is uploaded when a draw reads it through a
    /// table; one a shader picks by a computed index is brought up to date
    /// from here ([`HostHeap::texture_slots_due`]).
    pub(super) textures: Mutex<TextureQueue>,
    /// Slots whose speculative texture recheck another pass is recording.
    pub(super) checking: Mutex<std::collections::HashSet<u32>>,
    /// What `textures` holds, read without its lock ([`QueueMarks`]).
    pub(super) marks: std::sync::Arc<QueueMarks>,
    /// Per-slot `(seq << 1) | keeps` generation bumped under `made.lock(index)`
    /// on every `TextureQueue` state change so published [`QueueBatch`] flushes
    /// drop superseded ops and stay linearizable with lock-free `marks` skips.
    pub(super) slot_state: Box<[std::sync::atomic::AtomicU32]>,
    /// Capacity hints for [`Due`] (`again`, `fresh`, `checked`), pre-allocated
    /// before taking `textures`'s lock so steady-state passes avoid reallocs
    /// inside the critical section.
    pub(super) due_hints: [std::sync::atomic::AtomicUsize; 3],
    /// Per title slot, the frame (plus one; 0: never) in which a draw last
    /// read it through a table, or made a table it lies in (with
    /// [`TABLED_READ`] set if the draw read it). The draw that
    /// reads such a slot brings its texture up to date itself and the slot
    /// then leaves `textures`; a write of a slot that was a table's within
    /// the last [`TABLED_FRAMES`] frames is due only [`TABLED_GRACE`]
    /// frames later, by when its draw has read it. A title that builds a
    /// table per draw writes thousands of texture views a frame into slots
    /// only tables read (the title: some 2,500 a frame in its
    /// opening cutscene, a few hundred textures over and over), and every
    /// one of them stood in the queue of textures picked by index, ahead
    /// of or behind the ones shaders do pick by index.
    pub(super) tabled: Vec<std::sync::atomic::AtomicU32>,
    /// The title memory each placed texture view of this heap describes,
    /// by slot and by address ([`Spans`]): which slots a newer view of
    /// other memory there makes stale, and which to look at again when the
    /// runtime maps, unmaps or writes memory ([`remapped`]).
    pub(super) placed: std::sync::Arc<Mutex<Spans>>,
    /// The slots that may be in `placed` (a slot noted there is put here
    /// under its lock, and taken out when it is forgotten there; a slot
    /// another's view made stale stays, which says only "may"): a write of
    /// any other view needs nothing of `placed` ([`spans_quick`]).
    pub(super) spanned: Slots,
    /// Last remap processed by this heap. The lock also serializes its passes.
    pub(super) remap_cursor: Mutex<u64>,
    /// Hardware ray tracing (`VICTORY_HW_RT=1`): the title's slots holding a
    /// ray-tracing structure's view, by the console structure's address, so
    /// [`HostHeap::refresh_tlas`] points them at the host structure when it
    /// is built or made again elsewhere. (Ported from
    /// Leslie-d-a/VIctory-NVIDIA-HWRT 61e389e0; original by dakisback2 ecc49d5b.)
    pub(super) has_tlas_slots: std::sync::atomic::AtomicBool,
    pub(super) tlas_slots: Mutex<std::collections::HashMap<u32, u64>>,
}

/// Since the last frame line: writes that left `placed` alone
/// ([`spans_quick`]), writes that took its lock.
pub(crate) static SPANS_QUICK: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// Whether a slot's write of no placed texture view leaves `placed` alone
/// when the slot is not in it ([`HostHeap::spanned`]; `VICTORY_SPANS_QUICK=0`:
/// off; on by default). Ported from Belobug/VIctory-Belobug-AMD a284ca7
/// (on by default there). Saved 4 of the 16 ms the submitting thread waited
/// for the records pass with six recording threads (run city4, timeline 113).
fn spans_quick() -> bool {
    #[cfg(any(feature = "diagnostics", feature = "ab"))]
    if let Some(on) = crate::ab::pick("VICTORY_SPANS_QUICK") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SPANS_QUICK").is_none_or(|v| v != "0"))
}

/// The spans of every view heap made ([`HostHeap::placed`]), for the
/// texture code, which has no heap at hand ([`next_start`],
/// [`first_viewed`]).
static PLACED_SPANS: Mutex<Vec<std::sync::Weak<Mutex<Spans>>>> = Mutex::new(Vec::new());

/// Where the next texture placed inside `[start, end)` starts, past the
/// first bytes of the one at `start` ([`spans::HEAD`]): what is there of the
/// texture at `start` ends there, whatever its full size. `None`: no view
/// in a slot shaders pick by index describes memory in that range.
pub(crate) fn next_start(start: u64, end: u64) -> Option<u64> {
    let heaps = PLACED_SPANS.lock().unwrap_or_else(|e| e.into_inner());
    heaps
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .filter_map(|spans| spans.lock().unwrap_or_else(|e| e.into_inner()).next_start(start, end))
        .min()
}

/// The lowest level that a view of the placed texture at `start` shows,
/// over the slots shaders pick by index that hold one now. The title
/// views a texture from the first level it holds. `None`: no such slot.
pub(crate) fn first_viewed(start: u64) -> Option<u32> {
    let heaps = PLACED_SPANS.lock().unwrap_or_else(|e| e.into_inner());
    heaps
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .filter_map(|spans| spans.lock().unwrap_or_else(|e| e.into_inner()).first_viewed(start))
        .min()
}

/// Levels on demand (`crate::tiles`): where the placed textures start
/// whose first level with memory changed since a texture pass last took
/// them ([`HostHeap::texture_views_remade`]).
static RESHOWN: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// The first level with memory of the placed texture at `start` changed:
/// its slots are made again at the next texture pass.
pub(crate) fn levels_changed(start: u64) {
    RESHOWN.lock().unwrap_or_else(|e| e.into_inner()).push(start);
}

/// [`levels_changed`] once the submissions begun so far (that of the list
/// whose step calls this among them) have run.
pub(crate) fn levels_changed_after(start: u64) {
    let after = crate::host::submissions().0;
    RESHOWN_AFTER.lock().unwrap_or_else(|e| e.into_inner()).push((after, start));
}

static RESHOWN_AFTER: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

/// Slots that show a placed texture from another level than the title's view
/// in them says now, and are made from that view when the upload it needs
/// has run ([`HostHeap::texture_slot_flip`]).
struct Flip {
    /// The submission to wait for.
    after: u64,
    /// The heap (its address), the slot, where its record is and which
    /// record it was.
    heap: usize,
    index: u32,
    handle: u64,
    key: u64,
    /// The frame it was asked in, of a slot that shows nothing of the
    /// texture until then ([`HostHeap::texture_slot_show_after`]).
    late: Option<u64>,
}

/// Set while [`HostHeap::publish`] shows a slot the view its upload made:
/// the mirror that makes that view must not queue the slot as one the title
/// wrote (the upload is ours, and the slot is due for nothing).
static PUBLISHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a title slot shows a texture that is new to it only once the
/// submission with its upload has finished (`VICTORY_SHOW_AFTER=1`; off).
/// Shown at once, the lists already on the card read it by index while it is
/// made: all three losses whose report had the address book (n08, n11, n15)
/// were page faults in a texture made and shown in the last tenth of a
/// second.
pub(crate) fn show_after() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SHOW_AFTER").is_some_and(|v| v != "0"))
}

/// Whether a title slot that would show a texture made while submissions
/// begun before it may still run shows it only once those have finished
/// (`VICTORY_SHOW_NEW_LATER=1`; off: at once, as before). Also an A/B switch
/// in diag builds (`VICTORY_AB`).
///
/// Ported from Belobug/VIctory-Belobug-AMD 4cd2d13 and 91018a5, where it is
/// on by default: [`show_after`] leaves out slots made "at once" from a
/// draw's table, the texture pass's paths that are no upload of theirs, and
/// the heap's own look at buffer views; that fork's device losses with the
/// texture pool (steps-ab2, start-3, a user's play-1125-2107 without ray
/// tracing) were all page faults at the first byte of a texture in a block
/// made that millisecond, its slot changed "at once" while lists sent before
/// read that slot by index. `HostHeap::mirror` then holds such a slot on what
/// it showed (or the neutral texture) and flips it when every submission
/// begun before the texture was made has finished.
pub(crate) fn show_new_later() -> bool {
    #[cfg(any(feature = "diagnostics", feature = "ab"))]
    if let Some(on) = crate::ab::pick("VICTORY_SHOW_NEW_LATER") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SHOW_NEW_LATER").is_some_and(|v| v == "1"))
}

/// Slots [`show_new_later`] holds back now: heap, slot, record. (A slot
/// held back is held once, not again at each draw that reads it.)
static NEW_PENDING: std::sync::LazyLock<Mutex<std::collections::HashSet<(usize, u32, u64)>>> =
    std::sync::LazyLock::new(Default::default);

/// Slots held back by [`show_new_later`] since the start.
pub(crate) static NEW_LATER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The submissions begun when the host texture `view` shows was made, if
/// one begun before that may still run (`crate::pool::begun_before`). The
/// host texture is made here if it is not yet, as [`make`] would.
fn begun_before(view: &View) -> Option<u64> {
    // (Resolved first: the texture made here, a moment ago, is the case.)
    let shader = match view {
        View::Placed(false, resource, _) if resource[0] != 1 => placed_texture(view)?,
        View::Shader(..) => view.clone(),
        _ => return None,
    };
    let View::Shader(resource, _) = shader else {
        return None;
    };
    let texture = crate::resource::host_resource(resource as crate::object::This)?;
    crate::pool::begun_before(texture)
}

/// Slots shown late ([`show_after`]), the frames they waited, the longest;
/// those that were given the neutral texture meanwhile; those not shown any
/// more when their time came.
static LATE: [std::sync::atomic::AtomicU64; 5] = [const { std::sync::atomic::AtomicU64::new(0) }; 5];

/// What a texture slot showed before its last write: its record (0: null or
/// the neutral texture), when (ms), and the submissions begun and finished.
#[cfg(feature = "diagnostics")]
static BEFORE: Mutex<std::collections::BTreeMap<u32, (u64, u64, (u64, u64), &'static str)>> =
    Mutex::new(std::collections::BTreeMap::new());

#[cfg(feature = "diagnostics")]
fn note_before(index: u32, was: u64, by: &'static str) {
    if crate::book::on() {
        let entry = (was, crate::host::now_ms(), crate::host::submissions(), by);
        BEFORE.lock().unwrap_or_else(|e| e.into_inner()).insert(index, entry);
    }
}

/// The kinds of texture a gray stand-in is made for, in the place of one
/// that is not there yet ([`neutral_of`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Neutral {
    /// 1x1, for 2D views and arrays.
    Flat,
    /// 1 texel wide, for 1D views and arrays.
    Line,
    /// 1x1x1, for 3D views.
    Volume,
    /// 1x1 with six faces, for cube views and cube arrays.
    Cube,
}

/// Whether 1D, 3D and cube views get a neutral stand-in of their kind
/// too, not a null view (`VICTORY_NEUTRAL_ALL_KINDS`, on unless `=0`: as
/// before, only 2D views and arrays). A null view reads as zeros, so a
/// cube or volume a material samples while its texture is not there yet
/// (waiting, unmade, let go) reads black where a 2D one already reads
/// gray. Defensive: which in-game black blotches (if any) this accounts
/// for is not yet attributed; [`NEUTRAL_KINDS`] counts the slots it covers.
pub(crate) fn neutral_all_kinds() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_NEUTRAL_ALL_KINDS").is_none_or(|v| v != "0"))
}

/// The gray (0x80 in every channel) stand-in texture of `kind`, made once.
fn neutral_of(kind: Neutral) -> Option<&'static ID3D12Resource> {
    static TEXTURES: [std::sync::OnceLock<Option<ID3D12Resource>>; 4] = [const { std::sync::OnceLock::new() }; 4];
    TEXTURES[kind as usize].get_or_init(|| make_neutral(kind)).as_ref()
}

/// Makes the gray stand-in of `kind` ([`neutral_of`]): one level of
/// R8G8B8A8 0x80, every face of a cube filled.
fn make_neutral(kind: Neutral) -> Option<ID3D12Resource> {
    let (dimension, depth_or_array) = match kind {
        Neutral::Flat => (D3D12_RESOURCE_DIMENSION_TEXTURE2D, 1u16),
        Neutral::Line => (D3D12_RESOURCE_DIMENSION_TEXTURE1D, 1),
        Neutral::Volume => (D3D12_RESOURCE_DIMENSION_TEXTURE3D, 1),
        Neutral::Cube => (D3D12_RESOURCE_DIMENSION_TEXTURE2D, 6),
    };
    let host = host()?;
    let device = &host.device;
    let (from, data) = host.upload_buffer(256)?;
    // SAFETY: the buffer's mapping; plain creation and recording,
    // waited for before what it names goes.
    unsafe {
        std::ptr::write_bytes(data, 0x80, 256);
        let mut made: Option<ID3D12Resource> = None;
        device
            .CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                D3D12_HEAP_FLAG_NONE,
                &D3D12_RESOURCE_DESC {
                    Dimension: dimension,
                    Width: 1,
                    Height: 1,
                    DepthOrArraySize: depth_or_array,
                    MipLevels: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    ..Default::default()
                },
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut made,
            )
            .ok()?;
        let made = made?;
        let queue: ID3D12CommandQueue = device
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, ..Default::default() })
            .ok()?;
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY).ok()?;
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &allocator, None).ok()?;
        let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                Width: 1,
                Height: 1,
                Depth: 1,
                RowPitch: 256,
            },
        };
        let source = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&from),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
        };
        // Every face of a cube from the same gray texel (3D: one slice).
        let subresources = if dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D { 1 } else { u32::from(depth_or_array) };
        for sub in 0..subresources {
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&made),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: sub },
            };
            list.CopyTextureRegion(&to, 0, 0, 0, &source, None);
        }
        list.Close().ok()?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).ok()?;
        crate::host::before_send(&queue);
        queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&list).ok()?)]);
        queue.Signal(&fence, 1).ok()?;
        // (Without an event: this waits.)
        fence.SetEventOnCompletion(1, windows::Win32::Foundation::HANDLE::default()).ok()?;
        if kind != Neutral::Flat {
            tracing::info!("textures: gray stand-in made for {kind:?} views (VICTORY_NEUTRAL_ALL_KINDS=0: a null view)");
        }
        Some(made)
    }
}

/// Makes the descriptor of a neutral stand-in ([`neutral_of`]) for a slot
/// of `view` at `at`, if the view is a 2D texture's or an array's (with
/// [`neutral_all_kinds`] also a 1D, 3D or cube texture's, of a stand-in of
/// that kind); else a null one of its kind.
fn neutral_for(view: &View, at: D3D12_CPU_DESCRIPTOR_HANDLE) -> Option<ID3D12Resource> {
    const TEXTURE1D: u32 = 2;
    const TEXTURE1D_ARRAY: u32 = 3;
    const TEXTURE2D: u32 = 4;
    const TEXTURE2D_ARRAY: u32 = 5;
    const TEXTURE3D: u32 = 8;
    const TEXTURECUBE: u32 = 9;
    const TEXTURECUBE_ARRAY: u32 = 10;
    let dimension = match view {
        View::Shader(_, Some(desc)) => desc[1],
        View::Placed(false, resource, desc) if resource[0] != 1 => desc[1],
        _ => 0,
    };
    let all = neutral_all_kinds();
    let srv = |dimension, anonymous| D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        ViewDimension: dimension,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: anonymous,
    };
    let (kind, desc) = match dimension {
        TEXTURE2D => (
            Neutral::Flat,
            srv(
                D3D12_SRV_DIMENSION_TEXTURE2D,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
            ),
        ),
        TEXTURE2D_ARRAY => (
            Neutral::Flat,
            srv(
                D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2DArray: D3D12_TEX2D_ARRAY_SRV { MipLevels: 1, ArraySize: 1, ..Default::default() },
                },
            ),
        ),
        TEXTURE1D if all => (
            Neutral::Line,
            srv(
                D3D12_SRV_DIMENSION_TEXTURE1D,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture1D: D3D12_TEX1D_SRV { MipLevels: 1, ..Default::default() } },
            ),
        ),
        TEXTURE1D_ARRAY if all => (
            Neutral::Line,
            srv(
                D3D12_SRV_DIMENSION_TEXTURE1DARRAY,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture1DArray: D3D12_TEX1D_ARRAY_SRV { MipLevels: 1, ArraySize: 1, ..Default::default() },
                },
            ),
        ),
        TEXTURE3D if all => (
            Neutral::Volume,
            srv(
                D3D12_SRV_DIMENSION_TEXTURE3D,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture3D: D3D12_TEX3D_SRV { MipLevels: 1, ..Default::default() } },
            ),
        ),
        TEXTURECUBE if all => (
            Neutral::Cube,
            srv(
                D3D12_SRV_DIMENSION_TEXTURECUBE,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 { TextureCube: D3D12_TEXCUBE_SRV { MipLevels: 1, ..Default::default() } },
            ),
        ),
        TEXTURECUBE_ARRAY if all => (
            Neutral::Cube,
            srv(
                D3D12_SRV_DIMENSION_TEXTURECUBEARRAY,
                D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    TextureCubeArray: D3D12_TEXCUBE_ARRAY_SRV { MipLevels: 1, NumCubes: 1, ..Default::default() },
                },
            ),
        ),
        _ => {
            null_for(view, at);
            return None;
        }
    };
    let (Some(texture), Some(host)) = (neutral_of(kind), host()) else {
        null_for(view, at);
        return None;
    };
    // SAFETY: a slot of our heap, a live texture of the view's kind.
    unsafe { host.device.CreateShaderResourceView(texture, Some(&desc), at) };
    NEUTRAL_KINDS[kind as usize].fetch_add(1, Ordering::Relaxed);
    Some(texture.clone())
}

/// Since the start: slots shown a gray stand-in by [`neutral_for`], by
/// kind ([`Neutral`]: 2D, 1D, 3D, cube). With `VICTORY_NEUTRAL_ALL_KINDS=0`
/// the last three stay 0 (those slots get a null view, as before).
pub(crate) static NEUTRAL_KINDS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

static FLIPS: Mutex<Vec<Flip>> = Mutex::new(Vec::new());

/// Deferred slot flips recorded into an open or not-yet-submitted command
/// list (`HostHeap::flip`), tracked so a one-shot decoration bake draw can
/// promote them out of the `neutral()` gray stand-in before sampling them.
pub(crate) struct PendingListFlip {
    id: u64,
    pub(crate) origin: (usize, u64),
    flip: Flip,
}

impl PendingListFlip {
    pub(crate) fn index(&self) -> u32 {
        self.flip.index
    }

    pub(crate) fn handle(&self) -> u64 {
        self.flip.handle
    }

    pub(crate) fn key(&self) -> u64 {
        self.flip.key
    }
}

static NEXT_PENDING_FLIP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static PENDING_LIST_FLIPS: Mutex<Vec<PendingListFlip>> = Mutex::new(Vec::new());
static PENDING_LIST_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn take_pending_list_flip(id: u64) -> Option<Flip> {
    if PENDING_LIST_COUNT.load(std::sync::atomic::Ordering::Acquire) == 0 {
        return None;
    }
    let mut pending = PENDING_LIST_FLIPS.lock().unwrap_or_else(|e| e.into_inner());
    let pos = pending.iter().position(|p| p.id == id)?;
    let entry = pending.swap_remove(pos);
    PENDING_LIST_COUNT.store(pending.len(), std::sync::atomic::Ordering::Release);
    Some(entry.flip)
}

fn remove_pending_list_flip(id: u64) {
    let _ = take_pending_list_flip(id);
}

/// Makes the slots whose new texture's upload has run
/// ([`HostHeap::texture_slots_flip`]); on any thread. Not if the heap is at
/// something else: the next texture pass does.
pub(crate) fn flip_now() {
    let _ = super::with_view_heap(HostHeap::texture_slots_flip);
}

/// Since the start: slots made from their new view after its upload had run,
/// and those the title had written again by then.
pub(crate) static FLIPPED: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// The key of the record at `handle`, a view's descriptor slot; 0: none.
fn record_key(handle: u64) -> u64 {
    // SAFETY: the handle is a descriptor slot in title memory.
    let [tag, i, generation] = unsafe { (handle as *const [u32; 3]).read_unaligned() };
    if tag == VIEW_TAG { u64::from(generation) << 32 | u64::from(i) } else { 0 }
}

/// Levels on demand (`crate::tiles`): where the placed textures start
/// whose last upload left a held level without tiles (the card had no
/// room, or no heap could be had), and when (`crate::host::moment`). A
/// texture pass makes their slots due again once the card has room
/// ([`HostHeap::texture_slots_waiting`]).
static WAITING: Mutex<std::collections::BTreeMap<u64, u64>> = Mutex::new(std::collections::BTreeMap::new());

/// The last upload of the placed texture at `start` left a held level
/// without tiles. A texture picked by index is uploaded once and then
/// only when its memory is found changed, and its staging buffer goes
/// with the upload: without this the level stayed empty (the texture
/// blurred, or black if no level had tiles) for as long as the title left
/// its memory alone, where a texture refused for want of room is tried
/// again.
pub(crate) fn levels_waiting(start: u64) {
    WAITING.lock().unwrap_or_else(|e| e.into_inner()).insert(start, crate::host::moment());
}

/// Placed textures (by the start of their memory) filled while the runtime
/// was remapping with less than was mapped of them
/// (`crate::texture::fill_unlocked`), whose slots the next texture pass
/// makes due again; and how often in a row that was, which ends it: memory
/// that is shown and cannot be read would be uploaded again every frame.
static SHORT: Mutex<(std::collections::BTreeSet<u64>, std::collections::BTreeMap<u64, u32>)> =
    Mutex::new((std::collections::BTreeSet::new(), std::collections::BTreeMap::new()));

/// Fillings in a row of one texture that got less than was mapped, after
/// which its slots wait for the next notice of its memory.
const SHORT_IN_A_ROW: u32 = 8;

/// The placed texture at `start` was filled with less than was mapped.
pub(crate) fn read_short(start: u64) {
    let mut short = SHORT.lock().unwrap_or_else(|e| e.into_inner());
    let times = short.1.entry(start).or_insert(0);
    *times += 1;
    if *times <= SHORT_IN_A_ROW {
        short.0.insert(start);
    }
}

/// The placed texture at `start` was filled with all that was mapped.
pub(crate) fn read_all(start: u64) {
    let mut short = SHORT.lock().unwrap_or_else(|e| e.into_inner());
    if !short.1.is_empty() {
        short.1.remove(&start);
    }
}

#[path = "host/spans.rs"]
mod spans;
pub(crate) use spans::{GONE_NEUTRAL, PAGE_WRITES, STALE, TABLED_WRITES, Spans, page_written, remapped, remapped_gathered, remapped_ranges, seen_since, tabled_reread};
use spans::{BAKE_PAGE_WRITTEN, COPIED_FRAMES, COPIED_GRACE, PAGE_WRITE_AFTER, PAGE_WRITTEN, REMAPPED, RemapQueue, SPANNED, TABLED_FRAMES, TABLED_GRACE, TABLED_READ, gone_neutral_on, join, stale_rule, tabled_out};
#[cfg(test)]
use spans::{REMAP_LIMIT, Rule, heads_meet};

#[path = "host/texture_queue.rs"]
mod texture_queue;
pub(crate) use texture_queue::{Checked, HOST_TEXTURES_LEFT_OUT, QueueBatch, QueueFlusher, QueueMarks, SERVED, TextureQueue, TextureRecheck, Told, any_held_textures, due_index, queue_host_textures};
use texture_queue::{Due, QueueOp, host_texture_left_out, not_taken, queue_marks};
#[cfg(test)]
use texture_queue::{FLAG_CHECKED, FLAG_MAPPED, NO_CHECKED, entry_census_kind, toggle_held_counter};


#[path = "host/view_math.rs"]
mod view_math;
pub(crate) use view_math::{DYNAMIC, OBJECT_TEXTURE_SLOTS, PLACED_TEXTURE_SLOTS, REFUSED_VIEWS, device_removed, is_texture_view, near_heaps, probe_view_limit, raw_view_counts};
#[cfg(feature = "diagnostics")]
pub(crate) use view_math::{describe_slots, shown_bytes, slot_story};
use view_math::{GPU_RANGES, Places, RAW_SRV_CUTS, RAW_UAV_CUTS, dynamic_slots, dynamic_slots_override, fill_places_one_to_one, raw_view_range, twinned, view_elements, view_home, view_stride_and_kind, view_stride_word};
#[cfg(test)] use view_math::{Cut, PORTABLE_DYNAMIC_CAP, PORTABLE_DYNAMIC_DEFAULT, PORTABLE_VIEWS, RAW_TWINS, UNCAPPED_VIEWS, dynamic_slots_for, max_shader_visible_views, off_elements, raw_range, view_kind, view_stride};


impl HostHeap {
    pub(crate) fn new(sampler: bool, count: u32) -> Option<Self> {
        Self::new_with(sampler, count, None, dynamic_slots_override())
    }

    fn new_with(
        sampler: bool,
        count: u32,
        null_override: Option<u32>,
        requested_dynamic: Option<u32>,
    ) -> Option<Self> {
        let host = host()?;
        let kind = if sampler {
            D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER
        } else {
            D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV
        };
        let make = |count: u32| -> windows::core::Result<ID3D12DescriptorHeap> {
            // SAFETY: plain heap creation.
            unsafe {
                host.device
                    .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                        Type: kind,
                        NumDescriptors: count,
                        Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                        NodeMask: 0,
                    })
            }
        };
        // A view heap ends at the null slot shaders clamp view indices to
        // (`probe_view_limit`), whatever the title's own count: the title's
        // slots, then the dynamic ones, then null up to and with that slot.
        if !sampler && null_override.is_none() {
            probe_view_limit();
        }
        let null = if sampler {
            0
        } else {
            null_override.unwrap_or_else(victory_shader::emit::view_heap_limit)
        };
        let raw = if sampler || null_override.is_some() {
            0
        } else {
            victory_shader::emit::raw_views()
        };
        let extra = if sampler {
            0
        } else {
            dynamic_slots(count, null, requested_dynamic)
        };
        let mut remapped = false;
        let (heap, count, size) = if null == 0 {
            match make(count + extra) {
                Ok(heap) => (heap, count, count + extra),
                Err(e) => {
                    tracing::warn!(error = %e, count, sampler, "no host descriptor heap");
                    return None;
                }
            }
        } else {
            let size = if raw == 0 { null + 1 } else { 2 * raw };
            // A title with more slots than the host's heap holds: place the ones
            // past the fit through a table ([`Places`]) instead of losing them.
            // `count` stays the title's, so a slot number still means the slot the
            // title made, and every slot keeps its bookkeeping.
            remapped = !sampler
                && count + extra > null
                && victory_shader::emit::view_remap()
                && null > extra + AS_IS
                && count > AS_IS;
            let fitted = if count + extra <= null || remapped {
                count
            } else {
                // shortcut: descriptors past the host's limit are left out; a title that reaches
                // them needs remapping. They read the null slot instead.
                let fitted = null - extra;
                tracing::warn!(
                    count,
                    fitted,
                    dynamic = extra,
                    "host view heap capped at {size} ({fitted} title + {extra} dynamic slots); views past {fitted} read a null slot"
                );
                fitted
            };
            match make(size) {
                Ok(heap) => (heap, fitted, size),
                Err(e) => {
                    tracing::warn!(error = %e, count, size, "no host view heap");
                    return None;
                }
            }
        };
        // The translation reads a slot's place out of the strides table when the
        // host places them, so every view heap of such a host fills that table:
        // with its own slots where they fit, and with the pool where they do not.
        let placing = !sampler && victory_shader::emit::view_remap() && null != 0;
        let places = remapped.then(|| Places::new(count, null, extra));
        if let Some(places) = &places {
            tracing::info!(
                count,
                size,
                as_is = places.as_is,
                dynamic_at = places.dynamic_at,
                pool = places.dynamic_at - places.as_is - 1,
                "host view heap holds {size} slots and the title has {count}: slots from {} on are placed through a table",
                places.as_is
            );
        }
        // SAFETY: a live heap.
        let (cpu, step) = unsafe {
            (
                heap.GetCPUDescriptorHandleForHeapStart().ptr,
                host.device.GetDescriptorHandleIncrementSize(kind),
            )
        };
        tracing::debug!(count, sampler, "host descriptor heap");
        // SAFETY: a live shader-visible heap.
        let gpu = unsafe { heap.GetGPUDescriptorHandleForHeapStart().ptr };
        GPU_RANGES.lock().unwrap_or_else(|e| e.into_inner()).push((
            gpu,
            u64::from(size) * u64::from(step),
            u64::from(step),
            sampler,
        ));
        let (strides, strides_wb) = (!sampler)
            .then(|| {
                // Header, one address per fitted title slot, and a null sentinel.
                let bytes = VIEW_ADDRESSES_OFFSET + (u64::from(count) + 2) * 8;
                let (buffer, data, wb) = host.upload_buffer_maybe_wb(bytes, crate::host::scratch_wb(host))?;
                // SAFETY: the buffer's whole mapping; a live buffer.
                let gpu = unsafe {
                    std::ptr::write_bytes(data, 0, bytes as usize);
                    data.add(VIEW_ADDRESSES_OFFSET as usize).cast::<u64>().write(u64::from(count));
                    buffer.GetGPUVirtualAddress()
                };
                if let Some(places) = &places {
                    places.fill(data);
                } else if placing {
                    fill_places_one_to_one(data, count);
                }
                crate::host::name(&buffer, || "view strides and guest addresses by heap slot".to_owned());
                Some(((buffer, gpu, data as usize), wb))
            })
            .flatten()
            .map_or((None, false), |(s, wb)| (Some(s), wb));
        let marks = std::sync::Arc::new(QueueMarks::new(if sampler { 0 } else { count as usize }));
        let h = HostHeap {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            buffer_sweep: Mutex::default(),
            buffer_frame: std::sync::atomic::AtomicU64::new(u64::MAX),
            heap,
            cpu,
            gpu,
            step,
            count,
            dynamic: extra,
            sampler,
            raw,
            twins: (0..if raw == 0 { 0 } else { count + extra }).map(|_| std::sync::atomic::AtomicBool::new(false)).collect(),
            #[cfg(feature = "diagnostics")]
            written: (0..if sampler || !crate::book::on() { 0 } else { size })
                .map(|_| std::sync::atomic::AtomicU32::new(0))
                .collect(),
            made: Made::new(count as usize),
            quick: (0..count).map(|_| std::sync::atomic::AtomicU64::new(0)).collect(),
            copied: Mutex::new(Vec::new()),
            waiting: Mutex::default(),
            away: Mutex::default(),
            gone_slots: Mutex::default(),
            kept: (0..count + extra).map(|_| Mutex::new(None)).collect(),
            next: Mutex::new(DynamicSlots::new(extra)),
            free: std::sync::atomic::AtomicU32::new(extra),
            strides,
            strides_wb,
            places,
            addressed: Slots::new(if sampler { 0 } else { count as usize }),
            buffers: Slots::new(count as usize),
            changed: Slots::new(count as usize),
            textures: Mutex::new(TextureQueue::with_marks_and_index(marks.clone(), due_index())),
            checking: Mutex::new(std::collections::HashSet::new()),
            marks,
            slot_state: (0..if sampler { 0 } else { count as usize })
                .map(|_| std::sync::atomic::AtomicU32::new(0))
                .collect(),
            due_hints: [const { std::sync::atomic::AtomicUsize::new(0) }; 3],
            tabled: (0..if sampler { 0 } else { count })
                .map(|_| std::sync::atomic::AtomicU32::new(0))
                .collect(),
            placed: {
                let spans = std::sync::Arc::<Mutex<Spans>>::default();
                if !sampler {
                    PLACED_SPANS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(std::sync::Arc::downgrade(&spans));
                }
                spans
            },
            spanned: Slots::new((count + extra) as usize),
            remap_cursor: Mutex::new(REMAPPED.lock().unwrap_or_else(|e| e.into_inner()).latest),
            has_tlas_slots: std::sync::atomic::AtomicBool::new(false),
            tlas_slots: Mutex::default(),
        };
        // A slot never written is undefined: shaders reading one (a slot
        // the title wrote in a way we do not know, or a table entry no
        // used-resource entry names) read a wild address. Every slot starts
        // null instead.
        let started = std::time::Instant::now();
        if let Err(e) = h.fill_null(kind, size) {
            tracing::warn!(error = %e, "host descriptor heap not made null");
        }
        tracing::debug!(ms = started.elapsed().as_millis(), "host descriptor heap made null");
        Some(h)
    }

    /// Makes the first `total` slots null: one null slot in a CPU-side heap,
    /// doubled by copies to a block, the block copied over the heap.
    fn fill_null(&self, kind: D3D12_DESCRIPTOR_HEAP_TYPE, total: u32) -> windows::core::Result<()> {
        const BLOCK: u32 = 1 << 16;
        let Some(host) = host() else { return Ok(()) };
        // SAFETY: plain heap creation and copies inside live heaps.
        unsafe {
            let block: ID3D12DescriptorHeap =
                host.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: BLOCK,
                    ..Default::default()
                })?;
            let start = block.GetCPUDescriptorHandleForHeapStart();
            let at = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: start.ptr + (i * self.step) as usize,
            };
            // (The twins are null buffer views.)
            let ends = if self.raw == 0 { [total, total] } else { [self.raw.min(total), total] };
            let mut done = 0;
            for (twin, end) in ends.into_iter().enumerate() {
                if done == end {
                    continue;
                }
                if self.sampler {
                    null_sampler(start);
                } else if twin == 1 {
                    null_buffer_view(start);
                } else {
                    null_view(start);
                }
                let mut filled = 1;
                while filled < BLOCK {
                    let n = filled.min(BLOCK - filled);
                    host.device.CopyDescriptorsSimple(n, at(filled), start, kind);
                    filled += n;
                }
                while done < end {
                    let n = BLOCK.min(end - done);
                    host.device.CopyDescriptorsSimple(n, self.cpu(done), start, kind);
                    done += n;
                }
            }
        }
        Ok(())
    }

    /// A plain point sampler at slot `index`, for sampler slots without a
    /// view.
    fn null_sampler(&self, index: u32) {
        null_sampler(self.at(index));
        self.put(index);
    }
}

/// A plain point sampler at `at`.
fn null_sampler(at: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let Some(host) = host() else { return };
    let desc = D3D12_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_POINT,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MaxAnisotropy: 1,
        ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
        ..Default::default()
    };
    // SAFETY: a slot of a sampler heap of ours.
    unsafe { host.device.CreateSampler(&desc, at) };
}

/// The queue of textures picked by index, locked by place `site`
/// (`super::queue_site`): for the places that hold it for many slots at a
/// time, how long it was held is counted when it is let go.
struct QueueGuard<'a> {
    queue: std::sync::MutexGuard<'a, TextureQueue>,
    held: Option<(usize, std::time::Instant)>,
}

impl std::ops::Deref for QueueGuard<'_> {
    type Target = TextureQueue;
    fn deref(&self) -> &TextureQueue {
        &self.queue
    }
}

impl std::ops::DerefMut for QueueGuard<'_> {
    fn deref_mut(&mut self) -> &mut TextureQueue {
        &mut self.queue
    }
}

impl Drop for QueueGuard<'_> {
    fn drop(&mut self) {
        if let Some((site, since)) = self.held {
            super::QUEUE_LOCK[2][site].fetch_add(since.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
    }
}


#[path = "host/heap_views.rs"]
mod heap_views;



#[path = "host/view_making.rs"]
mod view_making;
pub(crate) use view_making::{KEPT_VIEWS, TWINS, buffer_copy, buffer_range, placed_shape_address_code, uav_desc, view_address};
#[cfg(feature = "diagnostics")]
pub(crate) use view_making::view_outside_buffer;
#[cfg(test)]
pub(crate) use view_making::move_raw;
use view_making::{Kept, constant_bytes, constant_descs, keep_views, make, make_twinned, srv_desc, staged, tlas_srv, tlas_view_va};
#[cfg(test)] use view_making::{beside, buffer_view_ok, from_base, raw_window, twin_window};

/// What the texture view a slot is written with has to do with the one it
/// shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kin {
    /// A view of the same placed texture ([`same_placed_texture`]).
    Same,
    /// A texture of the same description placed elsewhere (moved, or one of
    /// its kind).
    Moved,
    /// One of the same format and shape in another size: the same texture
    /// with more or fewer levels, as a title streams it.
    Sized,
    /// A view of the same dimension, of another texture.
    Other,
    /// A view no shader that reads the one can read.
    None,
}

impl Kin {
    /// Whether the slot goes on showing what it shows, by [`keep_shown`].
    fn kept(self, keep: u8) -> bool {
        match self {
            Kin::Same => true,
            Kin::Moved | Kin::Sized => keep >= 1,
            Kin::Other => keep >= 2,
            Kin::None => false,
        }
    }
}

/// [`Kin`] of the view `old`, which a slot shows, and `new`.
fn kin(old: &View, new: &View) -> Kin {
    if same_placed_texture(old, new) {
        return Kin::Same;
    }
    if let (View::Placed(false, a, from), View::Placed(false, b, to)) = (old, new) {
        if a[0] == 1 || b[0] == 1 || from[1] != to[1] {
            return Kin::None;
        }
        // (Width, 64 bits, height, depth and levels, format: words 4 to 8.)
        if a[0] == b[0] && a[2..13] == b[2..13] {
            return Kin::Moved;
        }
        let (wide, high) = ([a[4], b[4]].map(u64::from), [a[6], b[6]].map(u64::from));
        return if from[0] == to[0] && a[0] == b[0] && wide[0] * high[1] == wide[1] * high[0] {
            Kin::Sized
        } else {
            Kin::Other
        };
    }
    let dimension = |view: &View| match view {
        View::Placed(false, resource, desc) if resource[0] != 1 => desc[1],
        View::Shader(r, Some(desc)) if crate::resource::buffer_bytes(*r as crate::object::This).is_none() => desc[1],
        _ => 0,
    };
    match (dimension(old), dimension(new)) {
        (0, _) | (_, 0) => Kin::None,
        (a, b) if a == b => Kin::Other,
        _ => Kin::None,
    }
}

/// Whether a slot that is written with a view of another texture goes on
/// showing the one it shows until the new one is made and its upload has run
/// (`VICTORY_KEEP_SHOWN`): 0: never, it reads as zeros, then as the neutral
/// texture; 1: one of the same kind in another place or size; 2: any of the
/// same dimension; `checked` (the default): as 1, except that a texture of
/// the same description placed elsewhere ([`Kin::Moved`]) is kept only when
/// both memories begin and end with the same 4 KiB.
fn keep_shown() -> u8 {
    #[cfg(any(feature = "diagnostics", feature = "ab"))]
    if let Some(on) = crate::ab::pick("VICTORY_KEEP_SHOWN") {
        return if on { 2 } else { 0 };
    }
    static KEEP: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *KEEP.get_or_init(|| std::env::var("VICTORY_KEEP_SHOWN").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(1))
}

/// `VICTORY_KEEP_SHOWN=checked`, on unless the variable holds a number: as 1,
/// except that a slot written with a texture of the same description placed
/// elsewhere ([`Kin::Moved`]) goes on showing the old one only where both
/// memories begin and end with the same bytes, i.e. the title moved the
/// texture. Otherwise it shows the neutral texture until the new one's upload
/// has run.
///
/// Why: "the same kind elsewhere" also matches a streamer reusing a slot for
/// a different texture of the same size and format (e.g. an albedo where a
/// mask or another character's map was), which renders rainbow-noise texels on
/// the surface until the upload lands, or a shirt showing another character's
/// map of the same size, a different one each run.
fn keep_checked() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_KEEP_SHOWN").map_or(true, |v| v.trim() == "checked"))
}

/// Since the start, under `VICTORY_KEEP_SHOWN=checked`: `[0]` moved slots
/// whose memories began and ended alike (kept), `[1]` moved slots whose
/// memories differed or were unreadable (shown neutral).
static CHECKED: [std::sync::atomic::AtomicU64; 2] = [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// Whether `old` stays in a slot rewritten with `new` until `new`'s upload
/// runs ([`keep_shown`], [`keep_checked`]).
fn kept_meanwhile(old: &View, new: &View) -> bool {
    match kin(old, new) {
        Kin::Same => true,
        Kin::Moved if keep_checked() => {
            let same = moved_whole(old, new);
            CHECKED[usize::from(!same)].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            same
        }
        kin => kin.kept(keep_shown()),
    }
}

/// Whether the memories of two placed texture views of one description begin
/// and end with the same bytes (4 KiB each end; title memory read as the
/// texture pass reads it). False where either cannot be read.
fn moved_whole(old: &View, new: &View) -> bool {
    let (View::Placed(false, resource, from), View::Placed(false, _, to)) = (old, new) else {
        return false;
    };
    let at = |d: &[u32]| u64::from(d[10]) | u64::from(d[11]) << 32;
    let Some(bytes) = crate::resource::placed_bytes(resource) else {
        return false;
    };
    same_ends(at(from), at(to), bytes, |at, out| crate::host::read_into(at as *const u8, out))
}

/// Whether `[a, a + bytes)` and `[b, b + bytes)` hold the same first and last
/// 4 KiB (all of them under 8 KiB), read by `read` (false: unreadable).
fn same_ends(a: u64, b: u64, bytes: u64, read: impl Fn(u64, &mut [u8]) -> bool) -> bool {
    const END: u64 = 4096;
    if a == 0 || b == 0 || bytes == 0 {
        return false;
    }
    let ends = if bytes <= 2 * END { vec![(0, bytes)] } else { vec![(0, END), (bytes - END, END)] };
    let (mut x, mut y) = (vec![0u8; END as usize * 2], vec![0u8; END as usize * 2]);
    ends.into_iter().all(|(offset, len)| {
        let len = len as usize;
        read(a + offset, &mut x[..len]) && read(b + offset, &mut y[..len]) && x[..len] == y[..len]
    })
}

/// Slots that showed a texture and were written with a view of another,
/// since the start, by [`Kin`] (moved, sized, other, none), and those of
/// them that kept what they showed.
static REWRITTEN: [std::sync::atomic::AtomicU64; 5] = [const { std::sync::atomic::AtomicU64::new(0) }; 5];

fn rewritten(kin: Kin, kept: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    let class = match kin {
        Kin::Moved | Kin::Same => 0,
        Kin::Sized => 1,
        Kin::Other => 2,
        Kin::None => 3,
    };
    REWRITTEN[class].fetch_add(1, Relaxed);
    REWRITTEN[4].fetch_add(u64::from(kept), Relaxed);
    let n: u64 = REWRITTEN[..4].iter().map(|n| n.load(Relaxed)).sum();
    if n.is_multiple_of(5000) {
        tracing::info!(
            "slots that showed a texture and were written with another, since the start: {} of the same kind elsewhere, {} of another size, {} others, {} of another dimension; {} of them kept what they showed meanwhile (VICTORY_KEEP_SHOWN); moved ones checked: {} with the same bytes kept, {} with other bytes shown neutral (VICTORY_KEEP_SHOWN=checked)",
            REWRITTEN[0].load(Relaxed),
            REWRITTEN[1].load(Relaxed),
            REWRITTEN[2].load(Relaxed),
            REWRITTEN[3].load(Relaxed),
            REWRITTEN[4].load(Relaxed),
            CHECKED[0].load(Relaxed),
            CHECKED[1].load(Relaxed)
        );
    }
}

/// Diagnostics: whether a texture that a slot showed until its new one came
/// holds the new one's bytes (the title moved it), by the bytes their host
/// copies were filled from: equal, different, not known.
#[cfg(feature = "diagnostics")]
fn same_bytes(old: u64, new: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    static SEEN: [std::sync::atomic::AtomicU64; 6] = [const { std::sync::atomic::AtomicU64::new(0) }; 6];
    let view = |key: u64| view_at(key as u32, (key >> 32) as u32);
    let (Some(old), Some(new)) = (view(old), view(new)) else {
        return;
    };
    let held = |view: &View| {
        let View::Placed(false, resource, desc) = view else {
            return None;
        };
        let address = u64::from(desc[10]) | u64::from(desc[11]) << 32;
        crate::resource::texture_held(crate::resource::texture_at_made(address, resource)?)
    };
    let class = match kin(&old, &new) {
        Kin::Moved => 0,
        Kin::Same | Kin::None => return,
        _ => 3,
    };
    let which = match (held(&old), held(&new)) {
        (Some(a), Some(b)) if a == b => 0,
        (Some(a), Some(b)) if a.0 == b.0 => 1,
        _ => 2,
    };
    SEEN[class + which].fetch_add(1, Relaxed);
    let n: u64 = SEEN.iter().map(|n| n.load(Relaxed)).sum();
    if n.is_multiple_of(1000) {
        let seen: Vec<u64> = SEEN.iter().map(|n| n.load(Relaxed)).collect();
        tracing::info!(
            "slots that went on showing another texture until the new one came, since the start: of one of the same kind elsewhere {} had the new one's bytes, {} others, {} not known; of others {}, {}, {}",
            seen[0], seen[1], seen[2], seen[3], seen[4], seen[5]
        );
    }
}

/// For `crate::popwatch`, since the start: slots made null as they were
/// written with another texture, such that kept the old one, slots given the
/// neutral texture, slots made null as their memory was another's.
#[cfg(feature = "diagnostics")]
pub(crate) fn pop_causes() -> [u64; 4] {
    use std::sync::atomic::Ordering::Relaxed;
    let all: u64 = REWRITTEN[..4].iter().map(|n| n.load(Relaxed)).sum();
    let kept = REWRITTEN[4].load(Relaxed);
    [all.saturating_sub(kept), kept, LATE[3].load(Relaxed), STALE[0].load(Relaxed)]
}

/// Whether a slot already made from its record is told so without the lock
/// (`VICTORY_QUICK_MIRROR=0`: with it, as before).
fn quick_mirror() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_QUICK_MIRROR").is_none_or(|v| v != "0"))
}

/// The records last seen of a heap, held ([`HostHeap::copied_begin`]).
pub(crate) struct Copied<'a> {
    at: *mut u8,
    len: usize,
    step: usize,
    _held: std::sync::MutexGuard<'a, Vec<u8>>,
}

// SAFETY: the bytes are reached through `changes` alone, whose callers take
// parts apart from one another; the guard stays with the thread that has it.
unsafe impl Sync for Copied<'_> {}

impl Copied<'_> {
    /// The slots of `records` (as the title has them now, from slot `first`
    /// on) that are not the ones last seen, which they are from here on.
    /// (`records`: as the caller read them, through the kernel, which fails on
    /// a page the title unmapped meanwhile where a read in place would fault:
    /// the title unmaps heap pages too.)
    ///
    /// # Safety
    /// No other call beside this one has any of these slots.
    pub(crate) unsafe fn changes(&self, first: u32, records: &[u8], out: &mut Vec<u32>) {
        let at = first as usize * self.step;
        let end = (at + records.len()).min(self.len);
        if at >= end {
            return;
        }
        // SAFETY: within the records held; the caller's slots alone.
        let last = unsafe { std::slice::from_raw_parts_mut(self.at.add(at), end - at) };
        changed_records(last, &records[..end - at], self.step, first, out);
    }

    /// As [`Copied::changes`] for the `count` records of title memory at
    /// `title` (slot `first` on), 32 bytes each, read where they are, each
    /// once ([`crate::safecopy::changed`]); `bits` is room. False when a page
    /// of them could not be read: those before it are done, the others
    /// stay as last seen.
    ///
    /// # Safety
    /// As [`Copied::changes`]; `title` is title memory (read by a copy that
    /// fails where a page is not there).
    pub(crate) unsafe fn changes_in_place(&self, first: u32, title: *const u8, count: usize, bits: &mut Vec<u64>, out: &mut Vec<u32>) -> bool {
        let at = first as usize * self.step;
        let count = count.min(self.len.saturating_sub(at) / 32);
        if self.step != 32 || count == 0 {
            return true;
        }
        bits.clear();
        bits.resize(count.div_ceil(64), 0);
        // SAFETY: within the records held; the caller's slots alone.
        let whole = unsafe { crate::safecopy::changed(title, self.at.add(at), count, bits) };
        for (n, &word) in bits.iter().enumerate() {
            let mut word = word;
            while word != 0 {
                out.push(first + (n * 64) as u32 + word.trailing_zeros());
                word &= word - 1;
            }
        }
        whole
    }

    /// The `count` records last seen from slot `first` on (fewer where the
    /// heap ends).
    ///
    /// # Safety
    /// As [`Copied::changes`]: no other call beside this one has any of
    /// these slots.
    pub(crate) unsafe fn seen(&self, first: u32, count: usize) -> &[u8] {
        let at = (first as usize * self.step).min(self.len);
        let len = (count * self.step).min(self.len - at);
        // SAFETY: within the records held; the caller's slots alone.
        unsafe { std::slice::from_raw_parts(self.at.add(at), len) }
    }
}

/// The records (`step` bytes each, the first is slot `first`) that differ
/// between `last` and `records` (of one length) go into `out` and `last`.
/// Most of a changed page is as it was: it is looked at sixteen records at a
/// time.
fn changed_records(last: &mut [u8], records: &[u8], step: usize, first: u32, out: &mut Vec<u32>) {
    const AT_A_TIME: usize = 16;
    let block = AT_A_TIME * step;
    for (b, (old, new)) in last.chunks_mut(block).zip(records.chunks(block)).enumerate() {
        if old == new {
            continue;
        }
        for (n, (old, new)) in old.chunks_exact_mut(step).zip(new.chunks_exact(step)).enumerate() {
            if old != new {
                old.copy_from_slice(new);
                out.push(first + (b * AT_A_TIME + n) as u32);
            }
        }
    }
}

#[cfg(test)]
mod changed_records_tests {
    use super::changed_records;

    #[test]
    fn changed_records_are_those_that_differ_one_by_one() {
        for (step, count) in [(32usize, 128usize), (32, 2048), (16, 77), (32, 5), (32, 17)] {
            let mut seed = 7u64;
            let mut random = move || {
                seed = seed.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
                (seed >> 33) as usize
            };
            let mut last: Vec<u8> = (0..step * count).map(|_| random() as u8).collect();
            let mut now = last.clone();
            let mut differ = Vec::new();
            for slot in 0..count {
                if random() % 9 == 0 {
                    now[slot * step + random() % step] ^= 1 + (random() % 255) as u8;
                    differ.push(1000 + slot as u32);
                }
            }
            let mut out = Vec::new();
            changed_records(&mut last, &now, step, 1000, &mut out);
            assert_eq!(out, differ);
            assert_eq!(last, now);
            out.clear();
            changed_records(&mut last, &now, step, 1000, &mut out);
            assert!(out.is_empty());
        }
    }
}

/// Whether both are shader views of one texture the title placed in
/// memory: the same address and the same resource description, whatever
/// part of it each shows.
fn same_placed_texture(a: &View, b: &View) -> bool {
    match (a, b) {
        (View::Placed(false, resource, desc), View::Placed(false, other, other_desc)) => {
            // (Words 1 and 13 are the filler of the description's layout, not
            // part of what a texture is: `crate::resource::texture_at`.)
            let same = |from: usize, to: usize| resource[from..to] == other[from..to];
            resource[0] != 1 && resource[0] == other[0] && same(2, 13) && desc[10..12] == other_desc[10..12]
        }
        _ => false,
    }
}

/// A shader view of a texture the title placed in memory itself, as a view
/// of the resource made for that memory (on first use).
pub(crate) fn placed_texture(view: &View) -> Option<View> {
    const BUFFER: u32 = 1;
    let View::Placed(false, resource, desc) = view else {
        return None;
    };
    if resource[0] == BUFFER {
        return None;
    }
    let address = u64::from(desc[10]) | u64::from(desc[11]) << 32;
    let texture = crate::resource::texture_at(address, resource)?;
    crate::resource::want_level(texture, crate::resource::first_mip(desc));
    Some(View::Shader(texture as usize, desc[..10].try_into().ok()))
}

/// A null view of the kind `view` is, for a slot whose view the host
/// cannot make: unordered access (to a buffer or a 2D texture) or a shader
/// view. Writes to it are dropped, reads give zeros.
fn null_for(view: &View, at: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let Some(host) = host() else { return };
    let is_buffer = |r: &usize| crate::resource::buffer_bytes(*r as crate::object::This).is_some();
    // Unordered views: whether a buffer, and the title's view dimension.
    let (buffer, dimension) = match view {
        View::Unordered(r, _, desc) => (
            is_buffer(r) || desc.is_some_and(|d| d[1] == 1),
            desc.map(|d| d[1]),
        ),
        View::Placed(true, resource, desc) => (resource[0] == 1, Some(desc[1])),
        // Shader views of buffers read nothing through a null buffer view:
        // a null 2D view where the shader expects a buffer is a mismatch
        // the hardware does not survive in general (GPU-based validation
        // reports it).
        View::Shader(r, desc) if is_buffer(r) || desc.is_some_and(|d| d[1] == 1) => {
            return null_buffer_view(at);
        }
        View::Placed(false, resource, _) if resource[0] == 1 => return null_buffer_view(at),
        // Textures: a null view of the title's dimension (1D, arrays, 3D,
        // cubes), not always 2D.
        View::Shader(_, Some(desc)) => return null_like(desc, at),
        View::Placed(false, _, desc) => {
            return null_like(desc[..10].try_into().unwrap_or(&[0; 10]), at);
        }
        View::Constant(..) => {
            let desc = D3D12_CONSTANT_BUFFER_VIEW_DESC::default();
            // SAFETY: a slot of our heap; a zero location makes a null view.
            return unsafe { host.device.CreateConstantBufferView(Some(&desc), at) };
        }
        _ => return null_view(at),
    };
    let desc = if buffer {
        D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R32_UINT,
            ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
            ..Default::default()
        }
    } else {
        null_uav_desc(dimension)
    };
    // SAFETY: a slot of our heap; a null resource is allowed with a desc.
    unsafe {
        host.device.CreateUnorderedAccessView(
            None::<&ID3D12Resource>,
            None::<&ID3D12Resource>,
            Some(&desc),
            at,
        )
    };
}

/// A null texture UAV of the title's view dimension (1D, 1D or 2D arrays,
/// 3D), 2D if it names none: a 2D null view where the shader writes a 3D
/// texture is a mismatch GPU-based validation reports (the world's wind
/// field, CS_CopyWindFieldBeforeUpdateWithSmooth, 2026-11-24).
fn null_uav_desc(dimension: Option<u32>) -> D3D12_UNORDERED_ACCESS_VIEW_DESC {
    let mut desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_UINT,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        ..Default::default()
    };
    match dimension.map(|d| D3D12_UAV_DIMENSION(d as i32)) {
        Some(D3D12_UAV_DIMENSION_TEXTURE1D) => {
            desc.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE1D;
        }
        Some(D3D12_UAV_DIMENSION_TEXTURE1DARRAY) => {
            desc.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE1DARRAY;
            desc.Anonymous.Texture1DArray = D3D12_TEX1D_ARRAY_UAV {
                ArraySize: 1,
                ..Default::default()
            };
        }
        Some(D3D12_UAV_DIMENSION_TEXTURE2DARRAY) => {
            desc.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE2DARRAY;
            desc.Anonymous.Texture2DArray = D3D12_TEX2D_ARRAY_UAV {
                ArraySize: 1,
                ..Default::default()
            };
        }
        Some(D3D12_UAV_DIMENSION_TEXTURE3D) => {
            desc.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE3D;
            desc.Anonymous.Texture3D = D3D12_TEX3D_UAV {
                WSize: u32::MAX,
                ..Default::default()
            };
        }
        _ => {}
    }
    desc
}

/// A buffer view that reads zeros (raw, as translated shaders mostly read
/// buffers).
fn null_buffer_view(at: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let Some(host) = host() else { return };
    let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV {
                NumElements: 1,
                Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                ..Default::default()
            },
        },
    };
    // SAFETY: a slot of our heap; a null resource is allowed with a desc.
    unsafe {
        host.device
            .CreateShaderResourceView(None::<&ID3D12Resource>, Some(&desc), at)
    };
}

/// A texture view that reads zeros with the dimension (and mip and array
/// counts) of the title's description `words`; 2D if it names none.
fn null_like(words: &[u32; 10], at: D3D12_CPU_DESCRIPTOR_HANDLE) {
    const TEXTURES: std::ops::RangeInclusive<u32> = 2..=10;
    if !TEXTURES.contains(&words[1]) {
        return null_view(at);
    }
    let Some(host) = host() else { return };
    // One mip, one slice or cube, plane 0: fields a null view still checks.
    let mut w = [0u32; 10];
    w[1] = words[1];
    match words[1] {
        6 => {}
        7 => w[5] = 1,
        3 | 5 | 10 => (w[5], w[7]) = (1, 1),
        _ => w[5] = 1,
    }
    let mut desc = srv_desc(&w);
    desc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.Shader4ComponentMapping = D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
    // SAFETY: a slot of our heap; a null resource is allowed with a desc.
    unsafe {
        host.device
            .CreateShaderResourceView(None::<&ID3D12Resource>, Some(&desc), at)
    };
}

/// A view that reads zeros, for slots whose view the host cannot make.
/// shortcut: slots with no view at all (kind unknown) get this null 2D
/// view; null buffer views there did not stop the world's low-address
/// page faults (2026-11-24, run w10), so they are not the cause.
fn null_view(at: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let Some(host) = host() else { return };
    let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV {
                MipLevels: 1,
                ..Default::default()
            },
        },
    };
    // SAFETY: a slot of our heap; a null resource is allowed with a desc.
    unsafe {
        host.device
            .CreateShaderResourceView(None::<&ID3D12Resource>, Some(&desc), at)
    };
}

#[cfg(test)]
#[path = "host/tests.rs"]
mod tests;

/// What is known of a record a list's tables hold, in that recording of the
/// list ([`HostHeap::make_listed`]).
#[derive(Clone, Copy)]
pub(crate) struct Listed {
    pub(crate) kind: Option<victory_shader::native::ResourceType>,
    pub(crate) texture: bool,
    /// Read at this epoch of the list ([`crate::host::HostList::epoch`]) with
    /// this depth target tested: up to date; and whether it is that target's.
    pub(crate) ready: (u64, usize, bool),
    /// The title's slot last noted for it, and whether the draw read it.
    pub(crate) tabled: Option<(u32, bool)>,
}

struct ListView {
    view: View,
    /// Its descriptor's slot in [`ListViews`]; its raw twin's is the next.
    at: u32,
    twin: bool,
    stride_word: u32,
    kept: Kept,
    listed: Listed,
}

/// The descriptors a thread made for one recording of a list, by the record
/// they were made from, in a heap the card does not see.
///
/// The title's culling and lighting dispatches each bind a table of their own
/// that differs in one constant buffer, and the same thirty views beside it:
/// each was found, checked, made and brought up to date anew for every
/// dispatch, some 2,500 indirect dispatches in the one recording job the
/// frame waits for last (timeline waits-2: 24 of 65 ms). Here a list makes a
/// view once, as it makes a table once (`crate::draw::State::tables`), and
/// copies its descriptor.
struct ListViews {
    recording: u64,
    heap: ID3D12DescriptorHeap,
    step: usize,
    start: usize,
    made: std::collections::HashMap<[u32; 3], ListView, std::hash::BuildHasherDefault<crate::host::AddressHash>>,
}

impl ListViews {
    const SLOTS: u32 = 8192;

    fn new() -> Option<ListViews> {
        let host = host()?;
        // SAFETY: plain object creation.
        unsafe {
            let heap: ID3D12DescriptorHeap = host
                .device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: Self::SLOTS,
                    ..Default::default()
                })
                .ok()?;
            let step = host.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
            LIST_VIEW_SLOTS.with(|range| range.set((start, start + Self::SLOTS as usize * step)));
            Some(ListViews { recording: 0, heap, step, start, made: Default::default() })
        }
    }

    fn slot(&self, i: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        debug_assert!(i < Self::SLOTS && !windows::core::Interface::as_raw(&self.heap).is_null());
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.start + i as usize * self.step }
    }
}

thread_local! {
    static LIST_VIEWS: std::cell::RefCell<Option<ListViews>> = const { std::cell::RefCell::new(None) };
    /// The CPU addresses of this thread's [`ListViews`] slots ([`beside`]),
    /// kept apart so they can be asked while `LIST_VIEWS` is borrowed.
    static LIST_VIEW_SLOTS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The view the record `words` names, as this thread made it for `recording`.
pub(crate) fn listed_view(recording: u64, words: [u32; 3]) -> Option<View> {
    LIST_VIEWS.with(|views| {
        let views = views.borrow();
        let views = views.as_ref().filter(|v| v.recording == recording)?;
        views.made.get(&words).map(|m| m.view.clone())
    })
}

/// Notes what is known of the record `words` in `recording`.
pub(crate) fn note_listed(recording: u64, words: [u32; 3], listed: Listed) {
    LIST_VIEWS.with(|views| {
        if let Some(views) = views.borrow_mut().as_mut().filter(|v| v.recording == recording)
            && let Some(made) = views.made.get_mut(&words)
        {
            made.listed = listed;
        }
    });
}

/// Whether a list makes a view its tables hold once (`VICTORY_LIST_VIEWS=0`:
/// for every table).
pub(crate) fn list_views() -> bool {
    crate::toggled!("VICTORY_LIST_VIEWS")
}

#[cfg(test)]
#[path = "host/zero_alloc_tests.rs"]
mod zero_alloc_tests;

#[cfg(test)]
#[path = "host/bake_flip_tests.rs"]
mod bake_flip_tests;

#[cfg(all(test, windows))]
#[path = "host/audit_regressions.rs"]
mod audit_regressions;

#[cfg(test)]
#[path = "host/view_limit_tests.rs"]
mod view_limit_tests;

thread_local! {
    /// Whether this thread is in [`QueueFlusher::mirror_for_pass`].
    static FOR_PASS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
