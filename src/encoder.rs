//! Top-level encoder. The symbol-coding layer (literal / matched-literal /
//! length / distance / rep) mirrors the verified [`crate::decoder`] exactly — each
//! encoder is the inverse of a decode path, so a round-trip is the proof.
//!
//! **STATUS: symbol layer done, driven by a greedy parser (L1b).** The greedy
//! parse produces *valid* (not yet byte-exact) streams: it exercises every symbol
//! encoder and is verified by round-tripping through both the Rust and C decoders.
//! Byte-exactness against `LzmaEnc_MemEncode` arrives with the BT4 match finder
//! (L2) and the optimal parser (L3), which replace the parser without touching
//! this symbol layer.

use std::collections::HashMap;

use crate::props::LzmaProps;
use crate::rangecoder::RangeEncoder;
use crate::state::{
    END_POS_MODEL_INDEX, LITERAL_NEXT_STATES, MATCH_LEN_MAX, MATCH_LEN_MIN, MATCH_NEXT_STATES,
    NUM_ALIGN_BITS, NUM_FULL_DISTANCES, NUM_LEN_TO_POS_STATES, NUM_POS_SLOT_BITS, NUM_STATES,
    PROB_INIT_VALUE, REP_NEXT_STATES, SHORT_REP_NEXT_STATES, START_POS_MODEL_INDEX,
};

const NUM_LIT_STATES: u32 = 7;
const NUM_POS_STATES_MAX: usize = 16;
const POS_SLOT_TABLE_LEN: usize = 1 << NUM_POS_SLOT_BITS;
const ALIGN_TABLE_LEN: usize = 1 << NUM_ALIGN_BITS;
const ALIGN_MASK: u32 = (1 << NUM_ALIGN_BITS) - 1;
const LEN_LOW_TABLE_LEN: usize = 8;
const LEN_HIGH_TABLE_LEN: usize = 256;

/// Length-coder probabilities (mirrors the decoder's `LenProbs`).
struct LenEnc {
    choice: u16,
    choice2: u16,
    low: [[u16; LEN_LOW_TABLE_LEN]; NUM_POS_STATES_MAX],
    mid: [[u16; LEN_LOW_TABLE_LEN]; NUM_POS_STATES_MAX],
    high: [u16; LEN_HIGH_TABLE_LEN],
}

impl LenEnc {
    fn new() -> Self {
        LenEnc {
            choice: PROB_INIT_VALUE,
            choice2: PROB_INIT_VALUE,
            low: [[PROB_INIT_VALUE; LEN_LOW_TABLE_LEN]; NUM_POS_STATES_MAX],
            mid: [[PROB_INIT_VALUE; LEN_LOW_TABLE_LEN]; NUM_POS_STATES_MAX],
            high: [PROB_INIT_VALUE; LEN_HIGH_TABLE_LEN],
        }
    }

    /// Encode a length symbol (0..=271, i.e. actual length minus `MATCH_LEN_MIN`)
    /// at `pos_state`. Inverse of `decoder::decode_len`.
    fn encode(&mut self, rc: &mut RangeEncoder, sym: u32, pos_state: usize) {
        if sym < 8 {
            rc.encode_bit(&mut self.choice, 0);
            rc.encode_tree(&mut self.low[pos_state], 3, sym);
        } else {
            rc.encode_bit(&mut self.choice, 1);
            if sym < 16 {
                rc.encode_bit(&mut self.choice2, 0);
                rc.encode_tree(&mut self.mid[pos_state], 3, sym - 8);
            } else {
                rc.encode_bit(&mut self.choice2, 1);
                rc.encode_tree(&mut self.high, 8, sym - 16);
            }
        }
    }
}

/// Encoder probability models (same logical layout as the decoder's `Probs`).
struct EncProbs {
    is_match: [[u16; NUM_POS_STATES_MAX]; NUM_STATES],
    is_rep: [u16; NUM_STATES],
    is_rep_g0: [u16; NUM_STATES],
    is_rep_g1: [u16; NUM_STATES],
    is_rep_g2: [u16; NUM_STATES],
    is_rep0_long: [[u16; NUM_POS_STATES_MAX]; NUM_STATES],
    pos_slot: [[u16; POS_SLOT_TABLE_LEN]; NUM_LEN_TO_POS_STATES as usize],
    spec_pos: [u16; NUM_FULL_DISTANCES as usize],
    align: [u16; ALIGN_TABLE_LEN],
    len: LenEnc,
    rep_len: LenEnc,
    literal: Vec<u16>,
}

impl EncProbs {
    fn new(lc: u32, lp: u32) -> Self {
        EncProbs {
            is_match: [[PROB_INIT_VALUE; NUM_POS_STATES_MAX]; NUM_STATES],
            is_rep: [PROB_INIT_VALUE; NUM_STATES],
            is_rep_g0: [PROB_INIT_VALUE; NUM_STATES],
            is_rep_g1: [PROB_INIT_VALUE; NUM_STATES],
            is_rep_g2: [PROB_INIT_VALUE; NUM_STATES],
            is_rep0_long: [[PROB_INIT_VALUE; NUM_POS_STATES_MAX]; NUM_STATES],
            pos_slot: [[PROB_INIT_VALUE; POS_SLOT_TABLE_LEN]; NUM_LEN_TO_POS_STATES as usize],
            spec_pos: [PROB_INIT_VALUE; NUM_FULL_DISTANCES as usize],
            align: [PROB_INIT_VALUE; ALIGN_TABLE_LEN],
            len: LenEnc::new(),
            rep_len: LenEnc::new(),
            literal: vec![PROB_INIT_VALUE; 0x300usize << (lc + lp)],
        }
    }
}

/// Map a 0-based distance to its 6-bit pos-slot (the `g_FastPos` lookup, computed
/// directly).
fn get_pos_slot(dist: u32) -> u32 {
    if dist < START_POS_MODEL_INDEX {
        return dist;
    }
    let n = 31 - dist.leading_zeros();
    (n << 1) | ((dist >> (n - 1)) & 1)
}

/// What the parser decided to emit at a position.
enum Op {
    Literal,
    /// New match: 1-based back-distance and actual length (>= 2).
    Match { dist: u32, len: u32 },
    /// Rep match: which of the 4 recent distances, and length (>= 2).
    Rep { idx: usize, len: u32 },
}

struct Encoder {
    rc: RangeEncoder,
    probs: EncProbs,
    state: u32,
    reps: [u32; 4], // 1-based distances
    lc: u32,
    lp_mask: u32,
    pb_mask: u32,
}

impl Encoder {
    fn new(props: &LzmaProps) -> Self {
        Encoder {
            rc: RangeEncoder::new(),
            probs: EncProbs::new(props.lc as u32, props.lp as u32),
            state: 0,
            reps: [1, 1, 1, 1],
            lc: props.lc as u32,
            lp_mask: (1u32 << props.lp) - 1,
            pb_mask: (1u32 << props.pb) - 1,
        }
    }

    #[inline]
    fn pos_state(&self, pos: usize) -> usize {
        (pos as u32 & self.pb_mask) as usize
    }

    /// Encode one literal at `pos`. Normal coding in literal states, matched coding
    /// (against the byte `rep0` back) otherwise.
    fn encode_literal(&mut self, input: &[u8], pos: usize) {
        let ps = self.pos_state(pos);
        self.rc.encode_bit(&mut self.probs.is_match[self.state as usize][ps], 0);

        let byte = u32::from(input[pos]);
        let prev = if pos == 0 { 0u32 } else { u32::from(input[pos - 1]) };
        let lit_state = (((pos as u32 & self.lp_mask) << self.lc) + (prev >> (8 - self.lc))) as usize;
        let base = 0x300 * lit_state;
        let table = &mut self.probs.literal[base..base + 0x300];

        if self.state < NUM_LIT_STATES {
            self.rc.encode_tree(table, 8, byte);
        } else {
            // matched literal — mirrors LitEnc_EncodeMatched (LzmaEnc.c:806).
            let match_byte = u32::from(input[pos - self.reps[0] as usize]);
            let mut offs = 0x100u32;
            let mut sym = byte | 0x100;
            let mut mb = match_byte;
            loop {
                mb <<= 1;
                let idx = (offs + (mb & offs) + (sym >> 8)) as usize;
                let bit = (sym >> 7) & 1;
                sym <<= 1;
                offs &= !(mb ^ sym);
                self.rc.encode_bit(&mut table[idx], bit);
                if sym >= 0x10000 {
                    break;
                }
            }
        }

        self.state = u32::from(LITERAL_NEXT_STATES[self.state as usize]);
    }

    /// Encode a distance for a new match (`len_symbol` = length - MATCH_LEN_MIN,
    /// `dist0` = 0-based back-distance). Inverse of the decoder's distance decode.
    fn encode_distance(&mut self, len_symbol: u32, dist0: u32) {
        let len_to_pos = len_symbol.min(NUM_LEN_TO_POS_STATES - 1) as usize;
        let pos_slot = get_pos_slot(dist0);
        self.rc
            .encode_tree(&mut self.probs.pos_slot[len_to_pos], NUM_POS_SLOT_BITS, pos_slot);

        if pos_slot >= START_POS_MODEL_INDEX {
            let num_direct = (pos_slot >> 1) - 1;
            let base = (2 | (pos_slot & 1)) << num_direct;
            let footer = dist0 - base;
            if pos_slot < END_POS_MODEL_INDEX {
                // reverse bit-tree over spec_pos with the shared base offset.
                self.rc.encode_tree_reverse(
                    &mut self.probs.spec_pos[base as usize..],
                    num_direct,
                    footer,
                );
            } else {
                self.rc
                    .encode_direct_bits(footer >> NUM_ALIGN_BITS, num_direct - NUM_ALIGN_BITS);
                self.rc
                    .encode_tree_reverse(&mut self.probs.align, NUM_ALIGN_BITS, footer & ALIGN_MASK);
            }
        }
    }

    /// Encode a new (non-rep) match of 1-based back-distance `dist` and length `len`.
    fn encode_match(&mut self, pos: usize, dist: u32, len: u32) {
        let ps = self.pos_state(pos);
        self.rc.encode_bit(&mut self.probs.is_match[self.state as usize][ps], 1);
        self.rc.encode_bit(&mut self.probs.is_rep[self.state as usize], 0);

        let len_symbol = len - MATCH_LEN_MIN;
        self.probs.len.encode(&mut self.rc, len_symbol, ps);
        self.encode_distance(len_symbol, dist - 1);

        self.reps[3] = self.reps[2];
        self.reps[2] = self.reps[1];
        self.reps[1] = self.reps[0];
        self.reps[0] = dist;
        self.state = u32::from(MATCH_NEXT_STATES[self.state as usize]);
    }

    /// Encode a rep match (`idx` in 0..4) of length `len` (>= 2).
    fn encode_rep(&mut self, pos: usize, idx: usize, len: u32) {
        let ps = self.pos_state(pos);
        let s = self.state as usize;
        self.rc.encode_bit(&mut self.probs.is_match[s][ps], 1);
        self.rc.encode_bit(&mut self.probs.is_rep[s], 1);

        if idx == 0 {
            self.rc.encode_bit(&mut self.probs.is_rep_g0[s], 0);
            self.rc.encode_bit(&mut self.probs.is_rep0_long[s][ps], 1); // len > 1
        } else {
            self.rc.encode_bit(&mut self.probs.is_rep_g0[s], 1);
            let dist = self.reps[idx];
            if idx == 1 {
                self.rc.encode_bit(&mut self.probs.is_rep_g1[s], 0);
            } else {
                self.rc.encode_bit(&mut self.probs.is_rep_g1[s], 1);
                if idx == 2 {
                    self.rc.encode_bit(&mut self.probs.is_rep_g2[s], 0);
                } else {
                    self.rc.encode_bit(&mut self.probs.is_rep_g2[s], 1);
                    self.reps[3] = self.reps[2];
                }
                self.reps[2] = self.reps[1];
            }
            self.reps[1] = self.reps[0];
            self.reps[0] = dist;
        }

        let len_symbol = len - MATCH_LEN_MIN;
        self.probs.rep_len.encode(&mut self.rc, len_symbol, ps);
        self.state = u32::from(REP_NEXT_STATES[self.state as usize]);
    }

    /// Flush the range coder (5 shifts) and return the completed stream.
    fn finish(self) -> Vec<u8> {
        self.rc.finish()
    }

    /// Encode a short rep (single byte at `rep0`).
    #[allow(dead_code)]
    fn encode_short_rep(&mut self, pos: usize) {
        let ps = self.pos_state(pos);
        let s = self.state as usize;
        self.rc.encode_bit(&mut self.probs.is_match[s][ps], 1);
        self.rc.encode_bit(&mut self.probs.is_rep[s], 1);
        self.rc.encode_bit(&mut self.probs.is_rep_g0[s], 0);
        self.rc.encode_bit(&mut self.probs.is_rep0_long[s][ps], 0);
        self.state = u32::from(SHORT_REP_NEXT_STATES[self.state as usize]);
    }
}

/// Length of the match at 1-based distance `dist` starting at `pos`, capped.
fn match_len_at(input: &[u8], pos: usize, dist: usize, max_len: usize) -> usize {
    let mut l = 0;
    while l < max_len && pos + l < input.len() && input[pos + l] == input[pos - dist + l] {
        l += 1;
    }
    l
}

/// A fast greedy parser (single hash candidate + rep check) used to exercise the
/// symbol layer. **Not** byte-exact with C — that is the optimal parser's job.
fn greedy_encode(input: &[u8], props: &LzmaProps) -> Vec<u8> {
    let mut enc = Encoder::new(props);
    let dict = props.dict_size as usize;
    let mut last: HashMap<u32, usize> = HashMap::new();
    let key = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);

    let mut pos = 0usize;
    while pos < input.len() {
        let max_len = (input.len() - pos).min(MATCH_LEN_MAX as usize);

        // Best rep match (prefer reps: cheaper to code).
        let mut best_len = 0usize;
        let mut best_rep = usize::MAX;
        if max_len >= MATCH_LEN_MIN as usize {
            for (i, &r) in enc.reps.iter().enumerate() {
                let d = r as usize;
                if d <= pos {
                    let l = match_len_at(input, pos, d, max_len);
                    if l >= MATCH_LEN_MIN as usize && l > best_len {
                        best_len = l;
                        best_rep = i;
                    }
                }
            }
        }

        // Fresh match via the hash candidate.
        let mut new_dist = 0usize;
        let mut new_len = 0usize;
        if max_len >= 4 {
            let k = key(&input[pos..]);
            if let Some(&cand) = last.get(&k) {
                let d = pos - cand;
                if d >= 1 && d <= dict {
                    let l = match_len_at(input, pos, d, max_len);
                    if l >= MATCH_LEN_MIN as usize {
                        new_len = l;
                        new_dist = d;
                    }
                }
            }
        }

        // Choose: a strictly longer fresh match beats the rep, else prefer rep.
        let op = if best_rep != usize::MAX && best_len >= new_len {
            Op::Rep { idx: best_rep, len: best_len as u32 }
        } else if new_len >= MATCH_LEN_MIN as usize {
            Op::Match { dist: new_dist as u32, len: new_len as u32 }
        } else {
            Op::Literal
        };

        let advance = match op {
            Op::Literal => {
                enc.encode_literal(input, pos);
                1
            }
            Op::Match { dist, len } => {
                enc.encode_match(pos, dist, len);
                len as usize
            }
            Op::Rep { idx, len } => {
                enc.encode_rep(pos, idx, len);
                len as usize
            }
        };

        // Record hash positions for everything we pass over.
        let end = pos + advance;
        while pos < end {
            if input.len() - pos >= 4 {
                last.insert(key(&input[pos..]), pos);
            }
            pos += 1;
        }
    }

    enc.finish()
}

/// Encode `input` to a raw LZMA stream. See module docs for status.
pub fn encode(input: &[u8], props: &LzmaProps) -> Vec<u8> {
    greedy_encode(input, props)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::decode_raw;

    /// The symbol layer is correct iff every stream it emits decodes back to the
    /// input. Exercises literal, matched-literal, length, all distance slots, and
    /// rep0-3 paths.
    fn roundtrip(input: &[u8]) {
        let props = LzmaProps::for_level(8, (input.len() as u32).max(1));
        let stream = encode(input, &props);
        assert_eq!(stream.first().copied(), Some(0), "stream starts with 0x00");
        let decoded = decode_raw(&stream, &props.decoder_props(), input.len());
        assert_eq!(decoded, input, "round-trip failed for {}-byte input", input.len());
    }

    #[test]
    fn roundtrip_edge_cases() {
        roundtrip(b"");
        roundtrip(b"A");
        roundtrip(b"AB");
        roundtrip(&[0u8; 1]);
        roundtrip(&[0u8; 4096]); // long rep0 run
        roundtrip(&[0xFFu8; 1000]);
    }

    #[test]
    fn roundtrip_repetitive() {
        roundtrip(&b"the quick brown fox jumps over the lazy dog. ".repeat(64));
        roundtrip(&b"abcabcabcabc".repeat(100)); // short period -> reps
    }

    #[test]
    fn roundtrip_far_distances() {
        // Period 256 forces matches at distance >= 256 (pos_slot >= 14: direct
        // bits + align tree).
        roundtrip(&(0..6000u32).map(|i| i as u8).collect::<Vec<_>>());
    }

    #[test]
    fn roundtrip_semi_random() {
        let data: Vec<u8> = (0..4000u32)
            .map(|i| (i.wrapping_mul(2654435761) >> 24) as u8)
            .collect();
        roundtrip(&data);
        // Mixed: random prefix then a repeat of it (long match across the middle).
        let mut mixed = data.clone();
        mixed.extend_from_slice(&data);
        roundtrip(&mixed);
    }
}
