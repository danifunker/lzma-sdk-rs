# ROADMAP

Build-out progress for the byte-exact LZMA SDK 23.01 encoder port. See
[`CLAUDE.md`](CLAUDE.md) for architecture and bit-exactness hazards.

Legend: `[ ]` todo · `[~]` in progress · `[x]` done & verified

## Verification rig (the enabler)

- [x] `cref` feature: `build.rs` + `cc` compiles the vendored C (`Z7_ST`) and a
      shim exposing `encode`/`props`/`decode` over FFI (MSVC, VS 2026).
- [x] C-only round-trip sanity test (proves the rig compiles & links on this box).
- [x] `decoder_props` verified == C `LzmaEnc_WriteProperties` (all hunk sizes).
- [~] `differential` test: Rust `encode` == C `LzmaEnc_MemEncode` — harness ready
      (`rust_encode_matches_c_reference`), `#[ignore]` until the encoder lands.

## L0 — Range coder *(ported, pending end-to-end proof)*

- [x] `RangeEncoder`: encode_bit / direct / tree / reverse-tree, 5× flush.
- [x] Empty-stream flush anchor (`[0,0,0,0,0]`).
- [ ] Confirmed byte-exact once `encode` produces real streams.

## L1 — Decoder + encoder symbol coding

- [x] Port `LzmaDec` (`decoder.rs`) — **verified** decoding real C streams across
      the corpus (`rust_decode_matches_c_reference`). Validates the shared model:
      range decode, literal/matched-literal, length, distance (SpecPos/align), rep
      handling, state machine.
- [x] Encoder probability model state (all prob arrays) + init to `PROB_INIT_VALUE`.
- [x] Encoder symbol layer: literal, matched-literal, length, distance (pos-slot /
      SpecPos / direct / align), new match, rep0-3 — each the inverse of a verified
      decode path.
- [x] Round-trip: `decode_raw(encode(x)) == x` (pure Rust) **and** C decodes the
      Rust output. Driven by a greedy parser (valid, **not** byte-exact yet).

## L2 — BT4 match finder

- [ ] Window / cyclic buffer + `ReadBlock` (init order: HighHash→LowHash→4→Read).
- [ ] 2/3/4-byte CRC rolling hash (`hash.rs`).
- [ ] BT4 `GetMatches` (cutValue=48; equal-length → smallest distance).
- [ ] `Skip`; match-list fixtures vs C (optional shim).

## L3 — Optimal parser

- [ ] Price models: literal, length, distance, align; periodic table rebuilds.
- [ ] `GetOptimum` DP + `opt[]` backtrace (strict `<` tie-breaks).
- [ ] First end-to-end byte-exact streams on small inputs.

## L4 — Full corpus byte-exact

- [ ] Byte-exact across corpus: zeros, text, executable, random, real CHD hunks.
- [ ] All CHD hunk sizes (4096, 19584, 65536, …).
- [ ] Decoder round-trips the whole corpus.

## L5 — Polish & publish

- [ ] Remove `#![allow(dead_code)]`; docs pass; `cargo doc` clean.
- [ ] Confirm crate-name availability; fill `repository`/metadata; tag release.

---

## Session log

- 2026-06-15: Scaffold complete (props/state/price/rangecoder done & tested,
  edition 2024, zero deps). Starting the verification rig.
- 2026-06-15: Differential rig live — vendored C builds via `cc`/MSVC, C
  round-trips pass, `decoder_props` confirmed byte-exact vs C.
- 2026-06-15: Decoder (`decoder.rs`) ported and verified decoding real C streams
  across the corpus. Shared probability model proven correct.
- 2026-06-15: Encoder symbol layer done (`encoder.rs`), driven by a greedy parser.
  Verified by round-trip through both the Rust and C decoders. All symbol encoders
  exercised. Next: BT4 match finder (L2) then optimal parser (L3) for byte-exact
  output — these swap out the parser only, leaving the symbol layer intact.
