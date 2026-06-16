# lzma-sdk-rs

A pure-Rust port of the **7-zip LZMA SDK 23.01** LZMA encoder whose output is
**byte-identical** to the C `LzmaEnc_MemEncode(...)` for the same input and
properties. A matching raw decoder is included for round-trip self-tests.

This exists so tools like [`chd-rs`] can *recreate* the exact bytes that 7-zip /
MAME's CHD codec produce, rather than merely producing a valid LZMA stream. The
existing Rust crates (`lzma-rs`, `xz2`, `lzma-sys`) wrap liblzma/xz — a different
encoder that emits different bytes.

> **Name:** `lzma-sdk-rs` is a working name. Verify it's free on crates.io before
> publishing.

## Output format

`encode` returns a **raw LZMA stream**: no 13-byte `.lzma` header and no
end-of-stream marker — exactly `LzmaEnc_MemEncode(..., writeEndMark = 0, ...)`.
The 5 decoder property bytes are obtained separately via `decoder_props`.

## API

```rust
use lzma_sdk_rs::{encode, decoder_props, LzmaProps};

// CHD uses level 8 with the dictionary reduced to the hunk size.
let props = LzmaProps::chd_for_hunk(65536);
let stream = encode(input, &props);     // raw LZMA, no header, no end marker
let dprops = decoder_props(&props);     // [u8; 5] for a decoder
```

With the `decode` feature, `decode_raw(stream, &dprops, out_len)` reverses it.

## Status

**`encode` is byte-identical to the C `LzmaEnc_MemEncode`.** The full pipeline is
implemented and verified against the compiled reference: properties, range coder,
BT4 match finder, the `GetOptimum` optimal parser, the symbol layer, and a
matching decoder. See [`CLAUDE.md`](CLAUDE.md) for the porting map and the
bit-exactness hazards, and [`ROADMAP.md`](ROADMAP.md) for milestone history.

## Testing

```sh
cargo test                            # pure-Rust: round-trips, props, unit tests
cargo test --features "cref decode"   # differential vs the compiled C reference
```

The `cref` feature compiles the vendored 7-zip C via `build.rs` and asserts the
Rust output equals `LzmaEnc_MemEncode` byte-for-byte across a broad corpus and
over real files chunked at CHD hunk sizes. (A file-based gold-vector rig also
exists for environments without a C compiler; see
[`tests/gold/README.md`](tests/gold/README.md).)

## License

BSD-3-Clause. The upstream LZMA SDK is public domain (Igor Pavlov); credited as a
courtesy. See [`LICENSE`](LICENSE).

[`chd-rs`]: https://crates.io/crates/chd
