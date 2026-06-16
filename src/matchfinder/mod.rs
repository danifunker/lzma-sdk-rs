//! Match finder — a port of `CMatchFinder` (`LzFind.c` / `LzFind.h`), restricted
//! to the single-threaded BT4 (binary-tree, 4-byte hash) configuration that CHD
//! uses. Multithreading (`LzFindMt.*`, the `#ifndef Z7_ST` paths) is out of scope.
//!
//! **STATUS: stub.** This is milestone L2. The window/cyclic-buffer management and
//! `ReadBlock` live here; the BT4 search is in [`bt4`] and the rolling hash in
//! [`hash`].
//!
//! ## Bit-exactness hazards (see CLAUDE.md)
//! - **Init order** (`LzFind.c:574`): `Init_HighHash` → `Init_LowHash` →
//!   `Init_4` (position starts at **1**, not 0) → `ReadBlock`. The hash tables
//!   must be zeroed in that order and the starting position must be 1.
//! - The match list returned to the optimal parser must be ordered exactly as
//!   `MatchFinder_GetMatches` produces it (increasing length; for equal length the
//!   **smallest** distance), because the parser's tie-breaks depend on that order.

pub mod bt4;
pub mod hash;

/// One `(len, dist)` candidate produced by the match finder. `dist` is the LZMA
/// distance (0-based: an actual back-distance of `d` bytes is stored as `d - 1`
/// at the point it is range-coded, but the finder reports true distances).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub len: u32,
    pub dist: u32,
}

/// BT4 match finder over an input buffer. Fields and lifecycle mirror
/// `CMatchFinder`; filled in at milestone L2.
pub struct MatchFinder<'a> {
    input: &'a [u8],
    dict_size: u32,
    // window/cyclic buffer, son[] tree, hash tables, cyclic position, etc.
}

impl<'a> MatchFinder<'a> {
    /// Construct and initialize the finder for `input` with dictionary `dict_size`
    /// (`MatchFinder_Create` + `MatchFinder_Init`, with the init order above).
    pub fn new(input: &'a [u8], dict_size: u32) -> Self {
        let _ = (dict_size,);
        MatchFinder {
            input,
            dict_size,
        }
    }

    /// Number of input bytes not yet consumed (`GetNumAvailableBytes`).
    pub fn num_available(&self) -> u32 {
        todo!("L2: track read position against the window")
    }

    /// Find all matches at the current position, appending `(len, dist)` pairs in
    /// the finder's canonical order, then advance by one byte
    /// (`MatchFinder_GetMatches` / `Bt4_MatchFinder_GetMatches`).
    pub fn get_matches(&mut self, _out: &mut Vec<Match>) {
        todo!("L2: BT4 search via bt4::get_matches")
    }

    /// Advance `num` positions without reporting matches (`MatchFinder_Skip`),
    /// keeping the tree/hash up to date.
    pub fn skip(&mut self, _num: u32) {
        todo!("L2: skip while maintaining the binary tree")
    }
}
