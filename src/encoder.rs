//! Top-level encoder — a port of `LzmaEnc_MemEncode` and its `LzmaEnc_CodeOneBlock`
//! main loop (`LzmaEnc.c:2080-2700`, `:3080`), tying together the props, the
//! probability models, the match finder, the optimal parser, and the range coder.
//!
//! **STATUS: stub.** The probability-model layout and init (milestone L1) and the
//! encode loop (L3) land here. The pipeline is:
//!
//! 1. [`crate::props::LzmaProps`] — already normalized by the caller.
//! 2. Initialize the range coder ([`crate::rangecoder::RangeEncoder`]) and every
//!    probability array to [`crate::state::PROB_INIT_VALUE`].
//! 3. Build the price table ([`crate::price::ProbPrices`]).
//! 4. Create the match finder ([`crate::matchfinder::MatchFinder`]).
//! 5. Loop: [`crate::optimum`] picks the next literal/match/rep; range-code it;
//!    advance the finder. Update price tables periodically as the C does.
//! 6. Flush the range coder (exactly 5 shifts) — no end marker, since CHD encodes
//!    with `writeEndMark = 0`.

use crate::props::LzmaProps;

/// Encode `input` to a raw LZMA stream byte-identical to `LzmaEnc_MemEncode`.
///
/// See the module docs for the pipeline. The empty-input case still produces the
/// range coder's 5-byte flush, matching the C encoder.
pub fn encode(input: &[u8], props: &LzmaProps) -> Vec<u8> {
    let _ = (input, props);
    todo!("L1/L3: probability models, optimal-parse loop, range-code, flush")
}
