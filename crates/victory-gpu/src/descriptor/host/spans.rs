//! (Split out of descriptor/host.rs: the placed-texture span tracker, remap queue and tabled-read machinery.)
//!
use super::*;

/// Title memory by the placed texture views that describe it: per span of
/// memory (its start, its end at full size) the title slots holding a
/// view of a texture that takes exactly that span. A console title need
/// not clear a descriptor when it streams a texture out, so a newer view
/// that cannot be there together with an older one is all that says the
/// older one is stale ([`Rule`] says when that is). Views of one span with
/// different descriptions (the formats of one family, say) are one
/// texture's.
///
/// Spans may overlap: a texture's smallest levels lie at the start of its
/// memory, and a title that holds only those puts the next texture where
/// the larger ones would be (the title: three 512x256 textures
/// of 0x2c000 bytes each whose starts are 0x2000 and 0x4000 apart, all
/// three read by the same frame's draws, run 188). What is there of a
/// texture ends where the next one starts.
/// No host heap is needed, so it is tested without one.
#[derive(Default)]
pub(crate) struct Spans {
    /// When a newer view makes an older one stale.
    pub(super) rule: Rule,
    pub(super) by_start: std::collections::BTreeMap<u64, (u64, std::collections::BTreeSet<u32>)>,
    pub(super) by_slot: std::collections::HashMap<u32, u64>,
    /// The level each slot's view starts at, and where what it is read from
    /// ends ([`Spans::shows`]).
    pub(super) first: std::collections::HashMap<u32, (u32, u64)>,
    /// The bytes a placed texture takes, by resource description: worked
    /// out once for each (a title writes the views of a few thousand
    /// descriptions, thousands of times a frame).
    pub(super) sizes: std::collections::HashMap<[u32; 14], Option<u64>>,
}

/// When a view the title writes makes an older view of other memory stale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Rule {
    /// When it starts where the older one starts: at the same address
    /// with another length, or within the older one's first [`HEAD`]
    /// bytes (or the older within its own). No two textures share the
    /// block of their smallest levels. A view that only reaches into the
    /// address range of an older texture's larger levels says nothing.
    /// A texture shorter than [`HEAD`] has no head past its end
    /// ([`heads_meet`]): the next one may start right after it. A view
    /// at address 0 describes no memory and is not looked at.
    #[default]
    Start,
    /// Whenever their spans at full size overlap (the rule until run
    /// 188, where it made null the slots of textures packed as above:
    /// each view written took its neighbours out of the queue and off the
    /// card, for good). `VICTORY_STALE_TEXTURES=overlap`.
    Overlap,
    /// Never; a view that would be stale under [`Rule::Overlap`] is left
    /// out of the spans instead. `VICTORY_STALE_TEXTURES=0`, as before.
    Never,
}

/// The first bytes of a placed texture that are its own under
/// [`Rule::Start`]: the 4 KiB block its smallest levels share. (Of 129
/// pairs of overlapping neighbours in the listings of runs 188 and 189,
/// none starts closer than 0x2000 to the one before it.)
const HEAD: u64 = 4096;

/// Whether one of two spans starts inside the other's head: its first
/// [`HEAD`] bytes, or all of it where it is shorter than that. The title
/// packs its smallest textures back to back (colour tables of 256 bytes,
/// sixteen to a 4 KiB block): they start well within [`HEAD`] of one
/// another and share no byte.
pub(super) fn heads_meet(a: u64, a_end: u64, b: u64, b_end: u64) -> bool {
    let (low, low_end, high) = if a <= b { (a, a_end, b) } else { (b, b_end, a) };
    high < low.saturating_add(HEAD.min(low_end.saturating_sub(low)))
}

impl Spans {
    /// The bytes of title memory a placed texture with the resource
    /// description `desc` takes (`crate::resource::placed_bytes`).
    pub(super) fn bytes(&mut self, desc: &[u32; 14]) -> Option<u64> {
        if let Some(&known) = self.sizes.get(desc) {
            return known;
        }
        let bytes = crate::resource::placed_bytes(desc);
        self.sizes.insert(*desc, bytes);
        bytes
    }

    /// The starts of the spans that overlap `[start, end)`, each taken to
    /// end where the next one starts: the last span that starts before
    /// `start`, if it reaches past it at full size, and every span that
    /// starts inside.
    fn overlapping(&self, start: u64, end: u64) -> Vec<u64> {
        let before = self
            .by_start
            .range(..start)
            .next_back()
            .filter(|(_, span)| span.0 > start)
            .map(|(at, _)| *at);
        before.into_iter().chain(self.by_start.range(start..end).map(|(at, _)| *at)).collect()
    }

    /// Slot `index` holds a view of a texture in `[start, end)`. `newer`:
    /// the title wrote it now, so the slots whose views cannot be there
    /// with it ([`Rule`]) are stale: they are returned, and forgotten.
    /// Otherwise (a draw made the slot from what it held), and under
    /// [`Rule::Never`], a view that clashes with other spans is left out.
    pub(super) fn note(&mut self, index: u32, start: u64, end: u64, newer: bool) -> Vec<u32> {
        let same = |span: Option<&(u64, std::collections::BTreeSet<u32>)>| span.is_some_and(|s| s.0 == end);
        if self.by_slot.get(&index) == Some(&start) && same(self.by_start.get(&start)) {
            return Vec::new();
        }
        self.forget(index);
        // A view at address 0 describes no memory (the title writes views of
        // nothing, each with its own size): nothing can be there with it,
        // and it takes no other view's place.
        if end <= start || start == 0 {
            return Vec::new();
        }
        let rule = self.rule;
        // The spans the view cannot be there with.
        let clashing: Vec<u64> = match rule {
            Rule::Start => self
                .by_start
                .range(start.saturating_sub(HEAD - 1)..start.saturating_add(HEAD))
                .filter(|&(&at, span)| heads_meet(at, span.0, start, end))
                .map(|(at, _)| *at)
                .collect(),
            Rule::Overlap | Rule::Never => self.overlapping(start, end),
        };
        let mut stale = Vec::new();
        for at in clashing {
            if at == start && same(self.by_start.get(&at)) {
                continue;
            }
            if !newer || rule == Rule::Never {
                return stale;
            }
            if let Some((old_end, slots)) = self.by_start.remove(&at) {
                // The first of them are said with both spans, to tell a
                // replacement from a neighbour in one launch's log.
                static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 48 {
                    tracing::info!(
                        slot = index,
                        start = format_args!("{start:#x}"),
                        end = format_args!("{end:#x}"),
                        stale_start = format_args!("{at:#x}"),
                        stale_end = format_args!("{old_end:#x}"),
                        stale_slots = slots.len(),
                        rule = ?rule,
                        "a placed texture view makes older views of other memory stale"
                    );
                }
                for slot in slots {
                    self.by_slot.remove(&slot);
                    stale.push(slot);
                }
            }
        }
        self.by_start.entry(start).or_insert_with(|| (end, Default::default())).1.insert(index);
        self.by_slot.insert(index, start);
        stale
    }

    /// The view in slot `index` starts at level `first` of its texture; the
    /// memory of that and the smaller levels ends at `end`.
    pub(super) fn shows(&mut self, index: u32, first: u32, end: u64) {
        self.first.insert(index, (first, end));
    }

    /// Whether slot `index`'s view is read from memory at or past `start`.
    fn reaches(&self, index: u32, start: u64) -> bool {
        self.first.get(&index).is_none_or(|&(_, end)| end > start)
    }

    /// The lowest level a view of the texture at `start` starts at.
    pub(super) fn first_viewed(&self, start: u64) -> Option<u32> {
        self.by_start.get(&start)?.1.iter().filter_map(|slot| self.first.get(slot)).map(|&(first, _)| first).min()
    }

    /// The first span that starts inside `[start, end)` past the first
    /// [`HEAD`] bytes of it.
    pub(super) fn next_start(&self, start: u64, end: u64) -> Option<u64> {
        self.by_start.range(start.saturating_add(HEAD)..end).next().map(|(at, _)| *at)
    }

    /// The slots that hold a view of the texture at `start`.
    pub(super) fn slots_at(&self, start: u64) -> Vec<u32> {
        self.by_start.get(&start).map(|span| span.1.iter().copied().collect()).unwrap_or_default()
    }

    /// Slot `index` holds no placed texture view any more.
    pub(super) fn forget(&mut self, index: u32) {
        self.first.remove(&index);
        let Some(start) = self.by_slot.remove(&index) else {
            return;
        };
        if let Some(span) = self.by_start.get_mut(&start) {
            span.1.remove(&index);
            if span.1.is_empty() {
                self.by_start.remove(&start);
            }
        }
    }

    /// The slots whose texture's memory overlaps `[start, end)`.
    pub(super) fn slots_in(&self, start: u64, end: u64) -> Vec<u32> {
        self.overlapping(start, end)
            .iter()
            .filter_map(|at| self.by_start.get(at))
            .flat_map(|span| span.1.iter().copied())
            .filter(|&slot| self.reaches(slot, start))
            .collect()
    }

    /// The slots of the textures that hold bytes of `[start, end)`, for a
    /// write there: as [`Spans::slots_in`], but when a texture starts at
    /// `start` itself the one before it is left out (it ends where that
    /// one starts, and a request that fills a texture begins at its first
    /// byte: `slots_in` would name its neighbour with every such write).
    pub(super) fn slots_holding(&self, start: u64, end: u64) -> Vec<u32> {
        if end <= start {
            return Vec::new();
        }
        let before = if self.by_start.contains_key(&start) {
            None
        } else {
            self.by_start.range(..start).next_back().filter(|(_, span)| span.0 > start).map(|(_, span)| span)
        };
        before
            .into_iter()
            .chain(self.by_start.range(start..end).map(|(_, span)| span))
            .flat_map(|span| span.1.iter().copied())
            .filter(|&slot| self.reaches(slot, start))
            .collect()
    }
}

/// Title memory written behind the guards' back whose bytes are there
/// (DirectStorage's reads into physical pages, at the addresses the title
/// has them mapped; `crate::watch::title_memory_written`), since a texture
/// pass last took the ranges ([`page_written`]). Kept apart from
/// [`REMAPPED`] so that what such writes do is counted by itself.
pub(super) static PAGE_WRITTEN: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
/// Physical-page writes retained specifically for one-shot decoration/ped
/// texture bakes when `VICTORY_PAGE_WRITES` bit 2 is off (the default): normal
/// frames stay free of queue flooding while every bake still sees freshly
/// DirectStorage-streamed texture bytes immediately instead of waiting on
/// `RECHECK_FRAMES`.
pub(super) static BAKE_PAGE_WRITTEN: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

/// Since the start: such ranges kept for a pass; ranges dropped because no
/// pass took them; slots of placed textures that held bytes of them when a
/// pass took them; of those, the slots whose texture had been uploaded
/// before the write (out of the queue, or in it after an upload): they are
/// the ones that kept the bytes from before, and the ones made due when
/// `VICTORY_PAGE_WRITES` asks for it.
pub(crate) static PAGE_WRITES: [std::sync::atomic::AtomicU64; 4] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// Frames from the pass that takes a written range to the look at its
/// slots: the levels of one texture arrive in a few requests, and a look
/// two frames on takes those of the next frame with it.
pub(super) const PAGE_WRITE_AFTER: u64 = 2;

/// The bytes of a write the guards do not see are in title memory `[at,
/// at + len)`: the placed textures there changed with no descriptor
/// written and nothing mapped. Kept for the next texture pass
/// ([`HostHeap::texture_slots_page_written`]), as [`remapped`] keeps its
/// ranges; locks one mutex and calls nothing.
pub(crate) fn page_written(at: usize, len: usize) {
    // The hooked view heap's slots there changed with no hooked write.
    crate::heap_hooks::changed(at, len);
    use std::sync::atomic::Ordering::Relaxed;
    /// Ranges kept until a pass takes them.
    const MOST: usize = 1 << 15;
    let (start, end) = (at as u64, at.saturating_add(len) as u64);
    if end <= SPANNED[0].load(Relaxed) || start >= SPANNED[1].load(Relaxed) {
        return;
    }
    let mut ranges = PAGE_WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    PAGE_WRITES[0].fetch_add(1, Relaxed);
    if let Some(last) = ranges.last_mut()
        && last.1 == start
    {
        last.1 = end;
        return;
    }
    if ranges.len() >= MOST {
        PAGE_WRITES[1].fetch_add(ranges.len() as u64, Relaxed);
        ranges.clear();
    }
    ranges.push((start, end));
}

/// Recent title memory mappings, unmaps and writes, shared by all view heaps.
pub(super) static REMAPPED: Mutex<RemapQueue> = Mutex::new(RemapQueue::new());
pub(super) const REMAP_LIMIT: usize = 1 << 15;

pub(super) struct RemapQueue {
    pub(super) ranges: VecDeque<(u64, (u64, u64))>,
    pub(super) latest: u64,
    pub(super) evicted: u64,
    pub(super) published: u64,
    /// Earliest `latest` sequence at which full-queue unpublished compaction may
    /// run again after a non-shrinking or overflowing pass, bounding worst-case
    /// disjoint-write storms to amortized O(log N) under the global mutex.
    pub(super) compact_after: u64,
    #[cfg(test)]
    pub(super) compactions: usize,
}

impl RemapQueue {
    pub(super) const fn new() -> Self {
        Self {
            ranges: VecDeque::new(),
            latest: 0,
            evicted: 0,
            published: 0,
            compact_after: 0,
            #[cfg(test)]
            compactions: 0,
        }
    }

    /// Coalesce overlapping or touching unpublished ranges until a heap takes
    /// a snapshot of the queue. When full, compact the unpublished suffix
    /// before evicting published history so multi-threaded bursts over the
    /// same texture regions do not force spurious full-heap rescans, while
    /// backing off compaction after non-shrinking passes so disjoint write
    /// storms stay amortized O(log N) instead of sorting `REMAP_LIMIT` entries
    /// on every record under `REMAPPED`.
    pub(super) fn record(&mut self, start: u64, end: u64, limit: usize) -> bool {
        self.latest += 1;
        if limit == 0 {
            self.evicted = self.latest;
            return true;
        }
        if let Some((sequence, (last_start, last_end))) = self.ranges.back_mut()
            && *sequence > self.published
            && start <= *last_end
            && end >= *last_start
        {
            *sequence = self.latest;
            *last_start = (*last_start).min(start);
            *last_end = (*last_end).max(end);
            return false;
        }
        if self.ranges.len() == limit {
            if self.latest >= self.compact_after {
                let first_unpub = self.ranges.partition_point(|(seq, _)| *seq <= self.published);
                let unpub_len = self.ranges.len() - first_unpub;
                // When `unpub_len == 1`, the back-entry fast path above already
                // checked overlap with the sole unpublished range, so sorting
                // two guaranteed-disjoint ranges can never shrink the queue.
                if unpub_len >= 2 {
                    #[cfg(test)]
                    {
                        self.compactions += 1;
                    }
                    let mut unpub: Vec<(u64, u64)> = Vec::with_capacity(unpub_len + 1);
                    for (_, range) in self.ranges.drain(first_unpub..) {
                        unpub.push(range);
                    }
                    unpub.push((start, end));
                    join(&mut unpub);
                    let needed = first_unpub + unpub.len();
                    let mut overflow = false;
                    if needed > limit {
                        let drop_n = needed - limit;
                        for _ in 0..drop_n.min(self.ranges.len()) {
                            self.evicted = self.evicted.max(self.ranges.pop_front().unwrap().0);
                            overflow = true;
                        }
                        let room = limit.saturating_sub(self.ranges.len());
                        if unpub.len() > room {
                            self.evicted = self.latest;
                            overflow = true;
                            let keep_from = unpub.len() - room;
                            unpub.drain(..keep_from);
                        }
                    }
                    if overflow || unpub.len() * 4 > unpub_len * 3 {
                        let cooldown = unpub.len().max(2) as u64;
                        self.compact_after = self.latest.saturating_add(cooldown);
                    } else {
                        self.compact_after = 0;
                    }
                    for range in unpub {
                        self.ranges.push_back((self.latest, range));
                    }
                    return overflow;
                }
            }
            self.evicted = self.evicted.max(self.ranges.pop_front().unwrap().0);
            self.ranges.push_back((self.latest, (start, end)));
            return true;
        }
        self.ranges.push_back((self.latest, (start, end)));
        false
    }

    /// `None` means the heap missed an evicted range and must rescan.
    pub(super) fn snapshot(&mut self, cursor: u64) -> Option<Vec<(u64, u64)>> {
        self.published = self.latest;
        self.compact_after = 0;
        if cursor < self.evicted {
            return None;
        }
        let first = self.ranges.partition_point(|(sequence, _)| *sequence <= cursor);
        Some(self.ranges.iter().skip(first).map(|&(_, range)| range).collect())
    }
}

/// The lowest start and the highest end of any span of [`Spans`] so far
/// (the start is `u64::MAX` until there is one): what the runtime does to
/// memory outside is none of the texture pass's business.
pub(super) static SPANNED: [std::sync::atomic::AtomicU64; 2] = [
    std::sync::atomic::AtomicU64::new(u64::MAX),
    std::sync::atomic::AtomicU64::new(0),
];

/// Since the start: slots whose view a newer view of other memory there
/// made stale; ranges of memory noted as mapped, unmapped or written;
/// ranges dropped because no pass took them; slots made due by such
/// ranges; and made slots whose memory was found unmapped (made null).
pub(crate) static STALE: [std::sync::atomic::AtomicU64; 5] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 5];

/// Since the start: slots given up as streamed out that were shown the
/// neutral texture instead of a null view ([`HostHeap::texture_slot_gone`]),
/// and of them those put first in the queue when their memory was noted as
/// mapped again ([`HostHeap::texture_slots_remapped`]).
pub(crate) static GONE_NEUTRAL: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// Whether a slot given up as streamed out shows the neutral texture and goes
/// first in the queue when its memory comes back (`VICTORY_GONE_NEUTRAL=0`: a
/// null view, and its place among the others, as before). A null view reads
/// black: shirts, walls and faces the title streamed out for a moment stayed
/// black until the pass got to their slots again (runs f-a3 and f-b1, 539 and
/// 952 such slots).
pub(super) fn gone_neutral_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_GONE_NEUTRAL").is_none_or(|v| v != "0"))
}

/// When a view the title writes makes older views of other memory stale
/// ([`Rule`]): where it starts in the block of their smallest levels, by
/// default; `VICTORY_STALE_TEXTURES=0`: never, as before;
/// `VICTORY_STALE_TEXTURES=overlap`: wherever their spans overlap, the rule
/// until run 188.
pub(super) fn stale_rule() -> Rule {
    static RULE: std::sync::OnceLock<Rule> = std::sync::OnceLock::new();
    *RULE.get_or_init(|| match std::env::var("VICTORY_STALE_TEXTURES").as_deref() {
        Ok("0") => Rule::Never,
        Ok("overlap") => Rule::Overlap,
        _ => Rule::Start,
    })
}

/// The runtime mapped or unmapped title memory `[at, at + len)`, or is
/// about to write it through the kernel (`crate::watch`): the placed
/// textures there may have arrived, gone, or changed with no descriptor
/// written. The range is kept for the next texture pass
/// ([`HostHeap::texture_slots_remapped`]). Called with the runtime's own
/// locks held: this locks one mutex of its own and calls nothing.
pub(crate) fn remapped(at: usize, len: usize) {
    // While this thread changes many mappings at once ([`remapped_gathered`])
    // the range waits for the queue until the end of them; the heap's slots
    // are noted now, as always.
    let kept = GATHERED.with_borrow_mut(|kept| match kept {
        Some(kept) => {
            kept.push((at, len));
            true
        }
        None => false,
    });
    if kept {
        crate::heap_hooks::changed(at, len);
        return;
    }
    remapped_ranges([(at, len)]);
}

thread_local! {
    /// The ranges [`remapped`] keeps for the queue while this thread is in
    /// [`remapped_gathered`]; `None` outside it.
    static GATHERED: std::cell::RefCell<Option<Vec<(usize, usize)>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f`, which changes many mappings of title memory on this thread
/// (`VICTORY_MAP_ONCE=1`, the GPU's page-mapping copies): the ranges it
/// tells [`remapped`] of go into the queue at its end, in order, under one
/// taking of the queue's lock rather than one a range. The lock is the one
/// DirectStorage's workers take for every request they write
/// (`crate::watch::writing`). Nothing reads the queue for what `f` changes
/// before the title has its call back: the texture pass that takes them
/// runs at a later submission, or takes them at its next. Inside another
/// such call: as that one.
pub(crate) fn remapped_gathered<R>(f: impl FnOnce() -> R) -> R {
    /// At the end (or a panic): what was kept, into the queue.
    struct Flush;
    impl Drop for Flush {
        fn drop(&mut self) {
            if let Some(kept) = GATHERED.with_borrow_mut(Option::take) {
                record_ranges(kept);
            }
        }
    }
    if GATHERED.with_borrow(Option::is_some) {
        return f();
    }
    GATHERED.with_borrow_mut(|kept| *kept = Some(Vec::new()));
    let _flush = Flush;
    f()
}

/// Notes ranges in order while holding the texture invalidation queue once.
pub(crate) fn remapped_ranges(spans: impl IntoIterator<Item = (usize, usize)>) {
    let spans = spans.into_iter().inspect(|&(at, len)| {
        // The hooked view heap's slots there changed with no hooked write, and
        // what shows them may have (lock-free: `heap_hooks::changed`).
        crate::heap_hooks::changed(at, len);
    });
    record_ranges(spans);
}

/// [`remapped_ranges`] but for the heap's slots, which the caller noted.
fn record_ranges(spans: impl IntoIterator<Item = (usize, usize)>) {
    use std::sync::atomic::Ordering::Relaxed;
    // The queue's lock is taken once, for the first range that touches made
    // memory; each range is recorded as `remapped` did.
    let mut ranges = None;
    for (at, len) in spans {
        let (start, end) = (at as u64, at.saturating_add(len) as u64);
        if end <= SPANNED[0].load(Relaxed) || start >= SPANNED[1].load(Relaxed) {
            continue;
        }
        let ranges = ranges.get_or_insert_with(|| REMAPPED.lock().unwrap_or_else(|e| e.into_inner()));
        STALE[1].fetch_add(1, Relaxed);
        if ranges.record(start, end, REMAP_LIMIT) {
            STALE[2].fetch_add(1, Relaxed);
        }
    }
}

/// Ranges of memory, those that touch made one (DexNom/VIctory 921d8d3b:
/// several threads map and write, some 5,000 ranges a frame, the same
/// textures' over and over, and each was looked up).
pub(super) fn join(ranges: &mut Vec<(u64, u64)>) {
    ranges.sort_unstable();
    ranges.dedup_by(|next, last| {
        if next.0 > last.1 {
            return false;
        }
        last.1 = last.1.max(next.1);
        true
    });
}

/// Frames for which a slot a draw read through a table counts as a table's
/// slot ([`HostHeap::tabled`]).
pub(super) const TABLED_FRAMES: u64 = 240;

/// Frames a write of a table's slot waits in the queue for the draw that
/// reads it, before the slot is taken for one shaders pick by index.
/// Frames as `crate::frame::current` counts them: in its opening cutscene
/// The title begins two or three of them per frame it presents
/// (435 begun in the 353 s of run 52's, for some 140 presented).
pub(super) const TABLED_GRACE: u64 = 8;

/// Frames for which a record copied into a slot a draw read through a
/// table is left to such a draw ([`HostHeap::copied_tabled`]).
pub(super) const COPIED_FRAMES: u32 = 8;

/// Frames a record copied into any other slot waits for one, before it is
/// taken for one shaders pick by index ([`HostHeap::copied_wait`]).
pub(super) const COPIED_GRACE: u64 = 4;

/// In [`HostHeap::tabled`]: a draw read the slot in that frame.
pub(super) const TABLED_READ: u32 = 1 << 31;

/// Whether a slot's table stamp ([`HostHeap::tabled`]: the frame a draw's
/// table last showed it, plus one, in 31 bits; 0 never) is later than frame
/// `cutoff`, seen from frame `frame`. A stamp without [`TABLED_READ`] counts
/// too (a table showed the slot; whether the shader read it then is not
/// known): the answer errs toward "used". For slot eviction
/// (`crate::resource::slot_evict`; memory stack by skornuta,
/// skornuta/victory-memory-stack 57fb136, GPL-3.0).
pub(crate) fn seen_since(stamp: u32, cutoff: u64, frame: u64) -> bool {
    let stamp = stamp & !TABLED_READ;
    if stamp == 0 {
        return false;
    }
    let mask = !TABLED_READ;
    let now = (frame as u32).wrapping_add(1) & mask;
    let cut = (cutoff as u32).wrapping_add(1) & mask;
    // Ages back from now, in the stamps' 31 bits.
    let age = now.wrapping_sub(stamp) & mask;
    let limit = now.wrapping_sub(cut) & mask;
    age < limit
}

/// Since the start: writes of texture views into slots that count as a
/// table's (due later), and slots that left the queue because a draw read
/// them through a table; of the latter, those a draw read again in the
/// frame of their first read ([`tabled_reread`]).
pub(crate) static TABLED_WRITES: [std::sync::atomic::AtomicU64; 3] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 3];

/// Whether slots draws read through tables leave the queue of textures
/// picked by index; `VICTORY_TABLED_TEXTURES=1` keeps them in it as
/// before.
pub(super) fn tabled_out() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_TABLED_TEXTURES").is_none_or(|v| v != "1"))
}

/// Whether a table read of a slot the queue holds leaves it out also when
/// the slot was read through a table before in the same frame
/// (`VICTORY_TABLED_REREAD=1`; off: once a frame, as before).
///
/// A slot leaves the queue at its first table read of a frame only. The
/// title rewrites tables' slots while it records (a table per draw), so a
/// slot written after that read waits in the queue `TABLED_GRACE` frames
/// for a draw, and the draws that read it in the same frame do not take it
/// out: the pass takes it 8 frames later and finds it uploaded by those
/// draws, or nothing to do (17,000-58,000 slots in 5 s of a cutscene,
/// coolfox-20261126-223059; analysis 6.6). On, such a read takes it out
/// (asked by the queue's marks: needs `VICTORY_QUEUE_MARKS` on), and the
/// draw's gate for records it told of already (`Listed::tabled`) lets a
/// slot the queue holds through. Off by default: what a shader that picks
/// such a slot by index sees then comes from the draw's making of it, not
/// the pass's 8 frames later (a candidate of the flicker at scene loads,
/// analysis 6.12).
pub(crate) fn tabled_reread() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_TABLED_REREAD").is_some_and(|v| v == "1"))
}
