//! Optimal parser — a port of `GetOptimum` (`LzmaEnc.c:1300-1900`), the dynamic
//! program that chooses the cheapest literal/match/rep sequence. This is the heart
//! of the encoder and the hardest part to make bit-exact (~600 dense LOC of DP).
//!
//! **STATUS: stub.** Milestone L3.
//!
//! ## Bit-exactness hazards (see CLAUDE.md)
//! - **Tie-breaks use strict `<`, never `<=`** (`LzmaEnc.c:1361, 1406, 1465`). On
//!   equal price the *first* candidate must win. Replicate every comparison
//!   operator exactly — a single `<` flipped to `<=` diverges from the C output.
//! - Prices come from [`crate::price::ProbPrices`] and the per-state probability
//!   models; the `opt[]` cost table is filled forward and traced back.
//! - State transitions use the tables in [`crate::state`]; literal-after-match and
//!   short-rep handling pick specific probability arrays.

// L3: pub(crate) fn get_optimum(enc: &mut Encoder, position: u32) -> ParseResult { ... }
