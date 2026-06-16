//! Build script. Under the `cref` (C reference) feature, compiles the vendored
//! 7-zip LZMA SDK plus a small FFI shim so tests can diff the Rust encoder
//! against `LzmaEnc_MemEncode` byte-for-byte. Does nothing for normal builds —
//! the published crate excludes both this script and `cref/`, so consumers get a
//! pure-Rust, dependency-free library.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=cref/shim.c");
    println!("cargo:rerun-if-env-changed=LZMA_SDK_C_DIR");

    // Only touch the C toolchain when the differential rig is requested.
    if std::env::var_os("CARGO_FEATURE_CREF").is_none() {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    // Default to the vendored copy of the 7-zip LZMA SDK 23.01 (public domain),
    // so CI and a fresh checkout are self-contained. Override with LZMA_SDK_C_DIR
    // to diff against a different SDK checkout.
    let c_dir = std::env::var_os("LZMA_SDK_C_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("cref").join("vendor").join("lzma"));

    if !c_dir.join("LzmaEnc.c").exists() {
        panic!(
            "feature `cref` is enabled but the LZMA SDK C sources were not found at {}.\n\
             Point LZMA_SDK_C_DIR at a directory containing LzmaEnc.c.",
            c_dir.display()
        );
    }

    // Expose the vendored C directory to the differential tests (used as a source
    // of real, structured data at CHD hunk sizes).
    println!("cargo:rustc-env=LZMA_SDK_C_DIR={}", c_dir.display());

    // Single-threaded build (`Z7_ST` excludes the LzFindMt.* multithread paths,
    // which are out of scope for this port).
    cc::Build::new()
        .include(&c_dir)
        .define("Z7_ST", None)
        .warnings(false)
        .file(manifest.join("cref").join("shim.c"))
        .file(c_dir.join("LzmaEnc.c"))
        .file(c_dir.join("LzFind.c"))
        .file(c_dir.join("LzFindOpt.c"))
        .file(c_dir.join("LzmaDec.c"))
        .file(c_dir.join("CpuArch.c"))
        .file(c_dir.join("Alloc.c"))
        .compile("lzma_sdk_cref");
}
