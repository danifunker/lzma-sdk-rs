//! Raw LZMA decoder — a port of `LzmaDec` (`LzmaDec.c` / `LzmaDec.h`), used to
//! round-trip the encoder's output in self-tests. Compiled into test builds
//! always, and into normal builds only with the `decode` feature.
//!
//! **STATUS: stub.** Milestone L1 (needed as soon as the encoder emits real
//! bytes, to verify round-trips independently of the C gold vectors).
//!
//! This decodes a raw stream (no `.lzma` header, no end marker) given the 5
//! decoder property bytes and the known output length — the inverse of
//! [`crate::encode`] + [`crate::decoder_props`].

/// Decode `input` (a raw LZMA stream) into exactly `out_len` bytes, using the 5
/// decoder property bytes `props` (`LzmaDec_DecodeToBuf` with finish mode).
pub fn decode_raw(input: &[u8], props: &[u8; 5], out_len: usize) -> Vec<u8> {
    let _ = (input, props, out_len);
    todo!("L1: port LzmaDec for round-trip self-tests")
}
