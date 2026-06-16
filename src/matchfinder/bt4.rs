//! BT4 binary-tree match search — a port of `GetMatchesSpec1` / the BT4 path in
//! `LzFind.c`.
//!
//! **STATUS: stub.** Milestone L2.
//!
//! ## Bit-exactness hazards (see CLAUDE.md)
//! - Search depth is bounded by `cutValue` = `mc` = **48** for the level-8 CHD
//!   settings. The traversal must stop after exactly that many tree steps.
//! - For equal-length matches the search must yield the **smallest distance**.
//!   The left/right descent order of the binary tree is part of the contract and
//!   determines which candidate the optimal parser sees first.
//! - The maximum match length is clamped by both `MATCH_LEN_MAX` and the bytes
//!   available in the window.

// L2: pub(crate) fn get_matches(mf: &mut MatchFinder, out: &mut Vec<Match>) { ... }
