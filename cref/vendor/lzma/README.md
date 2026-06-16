# Vendored 7-zip LZMA SDK (C) — differential-test oracle

These are the **unmodified** C sources of the **7-zip LZMA SDK 23.01**
(2023-06-20) by Igor Pavlov, **placed in the public domain**. See the file
headers for the public-domain notice.

They exist solely as the *oracle* for the `cref` differential tests: `build.rs`
compiles them (with `Z7_ST`, single-threaded) together with `../shim.c` and the
tests assert that `lzma_sdk_rs::encode` is byte-identical to `LzmaEnc_MemEncode`.

This directory is **dev/CI-only**. It is excluded from the published crate
(`exclude` in `Cargo.toml`), so consumers get a pure-Rust, dependency-free
library. Only the subset needed for single-threaded encode + decode is vendored
(the six compiled units plus their transitive headers).

To diff against a different SDK checkout instead, set `LZMA_SDK_C_DIR` to its
`C/` directory.
