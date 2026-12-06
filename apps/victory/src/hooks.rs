//! Detours in the title's own code, placed after it is mapped and before
//! it runs.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The two fill functions as they were, for the detours below.
static TABLE_FILLS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// In place of a descriptor table fill `fn(binding block, layout, table)`:
/// the function fills the table, then the layer is told the table and its
/// layout, for the bind that follows on this thread
/// (`victory_gpu::tablefill`).
fn table_filled<const N: usize>(block: u64, layout: u64, table: u64) -> u64 {
    // SAFETY: the function as it was, three integer arguments; it returns
    // nothing, and `rax` is passed back as it comes.
    let original: extern "system" fn(u64, u64, u64) -> u64 =
        unsafe { std::mem::transmute(TABLE_FILLS[N].load(Ordering::Acquire)) };
    let result = original(block, layout, table);
    victory_hle::tablefill::filled(table, layout);
    result
}

extern "system" fn table_filled_gfx(block: u64, layout: u64, table: u64) -> u64 {
    table_filled::<0>(block, layout, table)
}

extern "system" fn table_filled_compute(block: u64, layout: u64, table: u64) -> u64 {
    table_filled::<1>(block, layout, table)
}

/// Detours the two functions that fill a transient descriptor table in the
/// image at `base`, and places the title's array of persistent tables, so
/// that the layer is told what each table a draw binds holds. Without them
/// no transient table is described and every draw or dispatch that reads
/// one is dropped: the layer has no other way to a table's contents. Call
/// before the title runs.
pub fn descriptor_tables(build: &victory_game::KnownBuild, base: usize) {
    const WITHOUT: &str = "every draw or dispatch that reads a transient descriptor table is dropped";
    let Some(tables) = build.descriptor_tables else {
        println!("hook           none for this build (descriptor table fills): {WITHOUT}");
        return;
    };
    victory_hle::tablefill::persistent_tables(
        base + tables.objects,
        tables.count,
        base + tables.made,
        tables.layout_at,
        tables.table_at,
    );
    let fills = [
        ("descriptor_table_fill", table_filled_gfx as *const () as usize),
        ("cctx_descriptor_table_fill_impl", table_filled_compute as *const () as usize),
    ];
    for (((name, hook), f), original) in fills.into_iter().zip(&tables.fills).zip(&TABLE_FILLS) {
        // SAFETY: the table is for this exact image (its hash), mapped at
        // `base`, and no title code runs yet.
        match unsafe { victory_loader::detour(base + f.rva, f.entry, f.rip_relative, hook, original) } {
            Ok(()) => println!("hook           {name} at title+{:#x} (descriptor tables)", f.rva),
            Err(e) => println!("hook           {name} at title+{:#x} not placed: {e}; {WITHOUT}", f.rva),
        }
    }
}
