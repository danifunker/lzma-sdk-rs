# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A pure-Rust port of the **7-zip LZMA SDK 23.01** single-threaded LZMA encoder
whose output is **byte-identical** to the C `LzmaEnc_MemEncode(...)`. Consumed by
`chd-rs` and others that must *recreate* the exact bytes 7-zip / MAME's CHD codec
produce — not merely emit a valid LZMA stream. (`lzma-rs`, `xz2`, `lzma-sys` wrap
liblzma/xz, a different encoder with different output.)

**Success criterion:** for every input in the test corpus,
`lzma_sdk_rs::encode(input, props)` equals the bytes the C `LzmaEnc_MemEncode`
returns — a **raw LZMA stream with no 13-byte header and no end marker**
(`writeEndMark = 0`). The 5 decoder property bytes are produced separately by
`decoder_props` (= `LzmaEnc_WriteProperties`).

This is bit-exactness-first work: a "working" encoder that produces valid LZMA is
**not** the goal if it differs from the C output by a single byte.

## Commands

```sh
cargo build                                    # build the library (pure Rust, zero deps)
cargo test                                     # round-trips, props, unit tests
cargo test --features decode                   # + the public decoder API surface
cargo test props                               # run one module's tests (substring filter)
cargo clippy --all-targets --features decode -- -D warnings   # lint as CI does
cargo fmt                                       # format
cargo doc --open                               # render the porting notes in module docs
```

`encode` is byte-exact with `LzmaEnc_MemEncode`. That guarantee is verified
against the real C **out-of-tree** — the C is not vendored here, keeping the crate
pure Rust with zero dependencies (runtime *and* build). The reproducible procedure
(build.rs + FFI shim + harness) is in
[`docs/comparing-against-the-c-oracle.md`](docs/comparing-against-the-c-oracle.md);
the in-tree tests are the pure-Rust round-trip corpus (`src/roundtrip_tests.rs`).
CI (`.github/workflows/`) runs `cargo test --features decode` on
Linux/Windows/macOS plus a lint job; `publish-crates-io.yml` is a tag-dispatched
release with a version/slim-tarball preflight.

## Source of truth: the C SDK (external)

The reference is the **public-domain 7-zip LZMA SDK 23.01** C. It is **not**
vendored in this repo. To port or debug a divergence, get the SDK (see
[`docs/comparing-against-the-c-oracle.md`](docs/comparing-against-the-c-oracle.md)
— `LZMA_SDK_C_DIR` points the differential rig at it; the port was originally
transcribed from `mame/3rdparty/lzma/C/`) and **read the C** — do not reconstruct
logic from memory. Module doc-comments cite specific `LzmaEnc.c` / `LzFind.c` line
numbers; keep those citations accurate when you touch the code.

Files in scope (single-threaded encode + decode-for-tests):

| C file | Rust module | Role |
| --- | --- | --- |
| `LzmaEnc.c` (props, range coder, `GetOptimum`, prob tables) | `props`, `rangecoder`, `price`, `state`, `optimum`, `encoder` | the encoder |
| `LzFind.c` / `LzFind.h` (BT4, hash chains, window) | `matchfinder/{mod,bt4}` | match finder |
| `LzHash.h` | `matchfinder/hash` | hash constants |
| `LzmaDec.c` / `.h` | `decoder` (test-only / `decode` feature) | round-trip decoder |
| `CpuArch.*`, `Alloc.*`, `7zTypes.h` | (folded into idiomatic Rust) | discarded shims |

**Out of scope:** `LzFindMt.*` (multithreading — the `#ifndef Z7_ST` blocks),
`Lzma2*`, `Xz*`, `7zDec`, `Bcj*`, `Ppmd*`, AES. License is public domain
(`../mame/3rdparty/lzma/DOC/lzma-sdk.txt`); this port is published BSD-3-Clause.

## Architecture

The encode pipeline (`src/encoder.rs` drives it):

```
LzmaProps (props.rs)            normalized params: lc/lp/pb, dict_size, fb, mc
   │
   ├─ probability models  ──────  arrays init to PROB_INIT_VALUE (state.rs)
   ├─ price table (price.rs)  ──  ProbPrices, rebuilt periodically as in C
   │
MatchFinder (matchfinder/) ───►  BT4 search (bt4.rs) returns (len,dist) candidates
   │                              using 2/3/4-byte rolling hash (hash.rs)
   ▼
GetOptimum (optimum.rs) ──────►  DP picks cheapest literal/match/rep next step
   │
   ▼
RangeEncoder (rangecoder.rs) ─►  range-codes the chosen symbol; flush ×5 at end
```

Module responsibilities:

- **`props.rs`** — `LzmaProps` + `for_level`/`chd_for_hunk` (port of
  `LzmaEncProps_Init`/`_Normalize`) and `decoder_props` (port of
  `LzmaEnc_WriteProperties`). **Done + tested.**
- **`state.rs`** — constants, the 12-state machine, next-state tables (verbatim).
  **Done + tested.**
- **`price.rs`** — `ProbPrices` price table + `GET_PRICE_*` helpers. **Done +
  tested** (`ProbPrices[0] == 0x80`).
- **`rangecoder.rs`** — `RangeEncoder`: `encode_bit`, `encode_direct_bits`,
  bit-tree encoders, `finish` (5× shift-low). **Ported**; verified only by the
  empty-flush anchor so far — needs differential confirmation once `encode` lands.
- **`matchfinder/`** — BT4 finder. **Done + verified byte-exact** vs C's
  `Bt4_MatchFinder_GetMatches`.
- **`decoder.rs`** — `LzmaDec` port. **Done + verified** decoding real C streams.
- **`optimum.rs`** / **`optimum_dp.rs`** — price tables + `GetOptimum` DP.
  **Done.**
- **`encoder.rs`** — `CodeOneBlock` loop + symbol layer. **Done — `encode` is
  byte-exact** with `LzmaEnc_MemEncode` across the corpus.

Public API (`src/lib.rs`, consumed by `chd-rs` — keep signatures stable):
`encode(&[u8], &LzmaProps) -> Vec<u8>`, `decoder_props(&LzmaProps) -> [u8; 5]`,
`decode_raw(&[u8], &[u8;5], usize) -> Vec<u8>` (test/`decode` feature),
`LzmaProps`.

## The exact settings CHD uses

`chdcodec.cpp:1310`: `LzmaEncProps_Init`, `level = 8`, `reduceSize = hunkbytes`,
`LzmaEncProps_Normalize`. After normalization (verified against `LzmaEnc.c:68`):

| Field | Value |
| --- | --- |
| `dict_size` | `min(1<<26, hunkbytes)`, floored at `kReduceMin = 4096` |
| `lc`, `lp`, `pb` | `3`, `0`, `2` |
| `fb` (fast bytes) | `64` |
| `mc` (match cycles / `cutValue`) | `48` |
| algo / btMode / numHashBytes | optimal parser / binary tree / `4` → **BT4** (fixed) |

`LzmaProps::chd_for_hunk(hunk_bytes)` reproduces exactly this.

## Bit-exactness hazards

These are the things that silently corrupt output. All are verified against the
vendored SDK.

1. **Range-coder flush is exactly 5 `shift_low` calls**, little-endian
   (`LzmaEnc.c:717`). Off-by-one corrupts every stream's tail. The first output
   byte is always `0x00` (the initial `cache`).
2. **`RC_NORM` renormalizes with a single `if`, not a loop** (`LzmaEnc.c:724`).
   The probability floor (~31/2048) guarantees one `<< 8` restores
   `range >= TOP_VALUE`. `low` is 64-bit; `shift_low` reads the carry from bit 32.
3. **Optimal-parser tie-breaks use strict `<`, never `<=`**
   (`LzmaEnc.c:1361, 1406, 1465`). On equal price the *first* candidate wins.
   Copy the comparison operators character-for-character.
4. **Match-finder init order** (`LzFind.c:574`): `Init_HighHash` → `Init_LowHash`
   → `Init_4` (**position starts at 1**, not 0) → `ReadBlock`.
5. **BT4 search depth = `cutValue` = `mc` = 48**, and for equal-length matches the
   search returns the **smallest distance**. The tree traversal order is part of
   the contract and determines what the parser sees first.
6. **Probabilities are 11-bit** (`kBitModelTotal = 2048`); the `ProbPrices[512→128]`
   table rounding (`LzmaEnc_InitPriceTables`, `LzmaEnc.c:830`) must match exactly.
7. **State transition tables** (`LzmaEnc.c:620-623`) select which prob arrays the
   next symbol uses — copied verbatim into `state.rs`.
8. **`dict_size` reduction** applies `min(dict_size, reduceSize)` with the 4096
   floor (`LzmaEnc.c:81`), affecting max match distance → match selection.
9. **`decoder_props` writes an *aligned* dictionary, not the raw `dict_size`**
   (`LzmaEnc.c:3037-3065`): round up to the next 1 MiB at/above 2 MiB, else the
   next `2^k` / `3·2^(k-1)`. A 19584-byte hunk encodes a dict of **24576**. Only
   the props bytes are aligned; the encoder's match finder uses the raw reduced
   `dict_size`.
10. **No SIMD / no `MY_CPU_*` influence** on the single-threaded path; ensure all
    `Z7_ST` multithread blocks stay excluded.

## Differential testing

Byte-exactness is verified against the C `LzmaEnc_MemEncode` **out-of-tree** (the C
is not vendored). Two reproducible procedures are documented in full —
[`docs/comparing-against-the-c-oracle.md`](docs/comparing-against-the-c-oracle.md):

- **Live FFI rig** (recommended): a `cref` feature (optional `cc` build-dep) builds
  the SDK from `LZMA_SDK_C_DIR` + an FFI shim, and `cargo test --features cref`
  asserts `encode == LzmaEnc_MemEncode` byte-for-byte (plus `decoder_props`,
  round-trips, and real-file chunks at CHD hunk sizes).
- **Offline gold vectors**: generate expected bytes once with the C, commit them,
  and let [`tests/differential.rs`](tests/differential.rs) assert `encode == gold`
  (corpus: all-zeros, repetitive text, random data, real CHD hunks at 4096 / 19584
  / 65536 / …).

In-tree, [`src/roundtrip_tests.rs`](src/roundtrip_tests.rs) runs the same corpus
through `decode_raw(encode(x)) == x` (pure Rust, no oracle) on every `cargo test`.
The rig was developed in-tree and later removed to keep the repo pure Rust; the
exact `build.rs`/shim/harness are reproduced in the doc and recoverable from git
history.

## Milestones

- **L0** Range coder + bit/tree/direct encoders. *(ported in `rangecoder.rs`;
  pending differential confirmation.)*
- **L1** Literal-only encoding + ported decoder; match C with a tiny dict.
- **L2** BT4 match finder + hash; verify match lists equal C's `GetMatches`.
- **L3** Optimal parser (`GetOptimum`); first end-to-end byte-exact streams.
- **L4** Full corpus byte-exact at all CHD hunk sizes; decoder round-trips.
- **L5** API polish, docs, publish (confirm crate name availability first).

## Conventions

- Keep module doc-comments' `LzmaEnc.c:NNN` / `LzFind.c:NNN` citations accurate.
- Prefer faithful transcription over "improved" Rust when bit-exactness is at
  stake; idiomatic refactors are fine for plumbing (allocation, I/O batching) that
  cannot affect output bytes — e.g. `rangecoder` writes to a `Vec` instead of the
  C `RC_BUF_SIZE` staging buffer.
- Edition **2024** (resolver 3), MSRV **1.85**. The crate has **zero
  dependencies** (pure `std`) — runtime *and* build; there is no `build.rs` and no
  vendored C (verify with `cargo tree -e all`, which shows only the crate). Keep it
  that way; it removes any chance of upstream code drifting the output bytes. The C
  oracle for differential testing is set up out-of-tree on demand (see
  [`docs/comparing-against-the-c-oracle.md`](docs/comparing-against-the-c-oracle.md));
  if a runtime dep ever becomes genuinely necessary, pin it to the latest release.
