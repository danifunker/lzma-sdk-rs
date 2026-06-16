//! Differential tests against the vendored C SDK, built by `build.rs` under the
//! `cref` feature. Run with:
//!
//! ```text
//! cargo test --features "cref decode"
//! ```
//!
//! The whole file compiles to nothing without the feature.
#![cfg(feature = "cref")]

use std::fs;
use std::os::raw::{c_int, c_uint};
use std::path::{Path, PathBuf};

use lzma_sdk_rs::{LzmaProps, decoder_props, encode};

unsafe extern "C" {
    fn lzma_sdk_rs_cref_encode(
        src: *const u8,
        src_len: usize,
        dst: *mut u8,
        dst_len: *mut usize,
        level: c_int,
        reduce_size: c_uint,
    ) -> c_int;
    fn lzma_sdk_rs_cref_props(props5: *mut u8, level: c_int, reduce_size: c_uint) -> c_int;
    fn lzma_sdk_rs_cref_decode(
        src: *const u8,
        src_len: usize,
        dst: *mut u8,
        out_len: usize,
        props5: *const u8,
    ) -> c_int;
}

/// C `LzmaEnc_MemEncode` for `input` at the given level / reduce size.
fn c_encode(input: &[u8], level: i32, reduce: u32) -> Vec<u8> {
    let mut dst = vec![0u8; input.len() + input.len() / 2 + 4096];
    let mut dst_len = dst.len();
    let res = unsafe {
        lzma_sdk_rs_cref_encode(
            input.as_ptr(),
            input.len(),
            dst.as_mut_ptr(),
            &mut dst_len,
            level,
            reduce,
        )
    };
    assert_eq!(res, 0, "C encode returned SRes {res}");
    dst.truncate(dst_len);
    dst
}

/// C `LzmaEnc_WriteProperties` (the 5 decoder property bytes).
fn c_props(level: i32, reduce: u32) -> [u8; 5] {
    let mut p = [0u8; 5];
    let res = unsafe { lzma_sdk_rs_cref_props(p.as_mut_ptr(), level, reduce) };
    assert_eq!(res, 0, "C props returned SRes {res}");
    p
}

/// C `LzmaDecode` of a raw stream into exactly `out_len` bytes.
fn c_decode(stream: &[u8], out_len: usize, props: &[u8; 5]) -> Vec<u8> {
    let mut dst = vec![0u8; out_len];
    let res = unsafe {
        lzma_sdk_rs_cref_decode(
            stream.as_ptr(),
            stream.len(),
            dst.as_mut_ptr(),
            out_len,
            props.as_ptr(),
        )
    };
    assert_eq!(res, 0, "C decode returned SRes {res}");
    dst
}

/// Deterministic xorshift PRNG bytes.
fn prng(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 24) as u8
        })
        .collect()
}

/// A broad corpus, mirroring the hazards the encoder must handle and the sizes
/// CHD uses. Includes inputs large enough to trigger periodic price rebuilds.
fn corpus() -> Vec<(&'static str, Vec<u8>)> {
    let text = b"the quick brown fox jumps over the lazy dog. ";
    let mut cases: Vec<(&'static str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("one", vec![0x42]),
        ("two", vec![0x42, 0x43]),
        ("zeros_100", vec![0u8; 100]),
        ("zeros_4k", vec![0u8; 4096]),
        ("zeros_65k", vec![0u8; 65536]),
        ("ff_1000", vec![0xFFu8; 1000]),
        ("text", text.repeat(64)),
        ("text_big", text.repeat(2000)),
        ("abc", b"abcabcabcabc".repeat(200)),
        ("counter", (0..6000u32).map(|i| i as u8).collect()),
        ("counter_big", (0..70000u32).map(|i| i as u8).collect()),
        ("random_4k", prng(4096, 1)),
        ("random_19584", prng(19584, 7)),
        ("random_65k", prng(65536, 99)),
    ];
    // Random prefix then its repeat (a long match spanning the middle).
    let r = prng(8000, 1234);
    let mut mixed = r.clone();
    mixed.extend_from_slice(&r);
    cases.push(("mixed", mixed));
    // Text with random noise injected, ~CHD hunk size.
    let mut noisy = text.repeat(500);
    let noise = prng(noisy.len(), 55);
    for (i, b) in noisy.iter_mut().enumerate() {
        if i % 37 == 0 {
            *b = noise[i];
        }
    }
    cases.push(("noisy_text", noisy));
    cases
}

#[test]
fn c_reference_round_trips() {
    // Proves the rig compiles, links, and runs: C encode -> C decode == input.
    for (name, input) in corpus() {
        let reduce = (input.len() as u32).max(1);
        let stream = c_encode(&input, 8, reduce);
        assert_eq!(
            stream.first(),
            Some(&0u8),
            "[{name}] LZMA stream starts with 0x00"
        );
        let props = c_props(8, reduce);
        let decoded = c_decode(&stream, input.len(), &props);
        assert_eq!(decoded, input, "[{name}] C round-trip mismatch");
    }
}

#[test]
fn decoder_props_match_c_reference() {
    // Independently confirms our decoder_props (including the aligned-dictionary
    // subtlety) against the real LzmaEnc_WriteProperties.
    for &hunk in &[4096u32, 19584, 65536, 100, 1 << 20, 1 << 21, 1 << 27] {
        let rust = decoder_props(&LzmaProps::chd_for_hunk(hunk));
        let c = c_props(8, hunk);
        assert_eq!(rust, c, "decoder_props mismatch at hunk {hunk}");
    }
}

#[cfg(feature = "decode")]
#[test]
fn rust_decode_matches_c_reference() {
    // The Rust decoder must correctly decode real streams produced by the C
    // encoder. This validates decoder.rs against ground truth, independent of the
    // (not-yet-built) Rust encoder. Run: cargo test --features "cref decode"
    for (name, input) in corpus() {
        let reduce = (input.len() as u32).max(1);
        let stream = c_encode(&input, 8, reduce);
        let props = c_props(8, reduce);
        let decoded = lzma_sdk_rs::decode_raw(&stream, &props, input.len());
        assert_eq!(decoded, input, "[{name}] Rust decode of C stream mismatch");
    }
}

#[test]
fn c_decodes_rust_encode() {
    // The C decoder must accept the Rust encoder's (greedy) streams — proves they
    // are valid LZMA, independent of byte-exactness.
    for (name, input) in corpus() {
        let reduce = (input.len() as u32).max(1);
        let props = LzmaProps::for_level(8, reduce);
        let stream = encode(&input, &props);
        let decoded = c_decode(&stream, input.len(), &props.decoder_props());
        assert_eq!(decoded, input, "[{name}] C decode of Rust stream mismatch");
    }
}

#[test]
fn rust_encode_matches_c_reference() {
    for (name, input) in corpus() {
        let reduce = (input.len() as u32).max(1);
        let props = LzmaProps::for_level(8, reduce);
        let rust = encode(&input, &props);
        let c = c_encode(&input, 8, reduce);
        assert_eq!(
            rust,
            c,
            "[{name}] Rust encode differs from C ({} bytes in)",
            input.len()
        );
    }
}

/// The vendored C directory (set by build.rs), used as a source of real data.
fn vendored_c_dir() -> PathBuf {
    match option_env!("LZMA_SDK_C_DIR") {
        Some(d) => PathBuf::from(d),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("mame")
            .join("3rdparty")
            .join("lzma")
            .join("C"),
    }
}

#[test]
fn rust_encode_matches_c_on_real_data() {
    // Real, structured data (the vendored C sources) chunked at the CHD hunk sizes,
    // diffed live against LzmaEnc_MemEncode. Complements the synthetic corpus.
    let dir = vendored_c_dir();
    let files = [
        "LzmaEnc.c",
        "LzmaDec.c",
        "LzFind.c",
        "7zTypes.h",
        "CpuArch.h",
    ];
    let hunks = [4096usize, 19584, 65536];
    let mut checked = 0usize;
    for f in files {
        let Ok(data) = fs::read(dir.join(f)) else {
            continue;
        };
        for &h in &hunks {
            if data.len() <= h {
                continue;
            }
            for (ci, chunk) in data.chunks(h).enumerate() {
                let reduce = chunk.len() as u32;
                let rust = encode(chunk, &LzmaProps::chd_for_hunk(reduce));
                let c = c_encode(chunk, 8, reduce);
                assert_eq!(
                    rust,
                    c,
                    "[{f} hunk={h} chunk={ci}] Rust != C ({} bytes)",
                    chunk.len()
                );
                checked += 1;
            }
        }
    }
    assert!(
        checked > 0,
        "no real-data files found under {}",
        dir.display()
    );
}
