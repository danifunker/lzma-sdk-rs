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

## L0 — Range coder ✅

- [x] `RangeEncoder`: encode_bit / direct / tree / reverse-tree, 5× flush.
- [x] Empty-stream flush anchor (`[0,0,0,0,0]`).
- [x] Confirmed byte-exact end-to-end (via L3's differential test).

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

## L2 — BT4 match finder ✅

- [x] In-memory buffer (full input; CHD data fits one cyclic buffer, no streaming
      window / normalization needed). `pos` starts at 1.
- [x] 2/3/4-byte CRC rolling hash (`hash.rs` + CRC table).
- [x] BT4 `GetMatches` (`GetMatchesSpec1` tree walk, cutValue=48) + `Skip`.
- [x] **Verified byte-exact vs C**: match lists identical to
      `Bt4_MatchFinder_GetMatches` across the corpus (via vtable shim,
      `matchfinder::cref_tests`).

## L3 — Optimal parser ✅

- [x] Price models: literal, length, distance, align; periodic rebuilds on the
      exact C cadence (`matchPriceCount >= 64`, `repLenEncCounter <= 0`).
- [x] `GetOptimum` DP + `Backward` backtrace + `ReadMatchDistances` (strict `<`
      tie-breaks; LIT:REP0 / REP:LIT:REP0 / MATCH:LIT:REP0 lookaheads).
- [x] **Byte-exact vs `LzmaEnc_MemEncode`** (`rust_encode_matches_c_reference`).

## L4 — Full corpus byte-exact ✅

- [x] Byte-exact across the corpus: empty/1/2-byte, zeros, 0xFF runs, text,
      abc-period, counter, random, mixed, noisy — including inputs >64 KiB that
      trigger the price-rebuild cadence and the `kNumOpts` overflow path.
- [x] CHD hunk sizes covered (4096, 19584, 65536).
- [x] Decoder round-trips the whole corpus (pure-Rust + C cross-check).
- [x] Real-data differential: the vendored C sources chunked at CHD hunk sizes,
      diffed live vs C (`rust_encode_matches_c_on_real_data`).

## L5 — Polish & publish

- [x] Removed `#![allow(dead_code)]`; pruned dead items; `cargo clippy` clean.
- [x] `cargo doc --no-deps` clean; `cargo fmt` applied.
- [x] Version set to `0.1.0`.
- [ ] Before publishing (needs human input): confirm `lzma-sdk-rs` is free on
      crates.io (couldn't reach the registry from this environment) and fill the
      `repository` URL in `Cargo.toml`, then `cargo publish` / tag.

---

## Session log

- 2026-06-15: Scaffold complete (props/state/price/rangecoder done & tested,
  edition 2024, zero deps). Starting the verification rig.
- 2026-06-15: Differential rig live — vendored C builds via `cc`/MSVC, C
  round-trips pass, `decoder_props` confirmed byte-exact vs C.
- 2026-06-15: Decoder (`decoder.rs`) ported and verified decoding real C streams
  across the corpus. Shared probability model proven correct.
- 2026-06-15: Encoder symbol layer done (`encoder.rs`), driven by a greedy parser.
  Verified by round-trip through both the Rust and C decoders.
- 2026-06-15: BT4 match finder done (`matchfinder/`), verified byte-exact vs C's
  Bt4_MatchFinder_GetMatches across the corpus.
- 2026-06-15: **L3 + L4 done — the encoder is byte-exact with LzmaEnc_MemEncode**
  across a broad corpus (`optimum.rs` + `optimum_dp.rs`). Price tables, GetOptimum
  DP, Backward, and the CodeOneBlock loop ported faithfully. Bug found & fixed:
  the DP's `reps` must persist across iterations (len==1 steps leave them
  unchanged).
- 2026-06-15: **L5 done — publish-ready.** Real-data differential added; dead code
  removed; clippy/doc/fmt clean; version 0.1.0. Only crates.io name check + repo
  URL remain (need human input). The port is complete.
