/* cref/shim.c -- minimal FFI shim over the vendored 7-zip LZMA SDK, used by the
 * differential tests to compare lzma-sdk-rs against the C reference. Built only
 * under the `cref` Cargo feature (see build.rs). C89-style declarations for MSVC
 * portability. */

#include <stdlib.h>

#include "LzmaEnc.h"
#include "LzmaDec.h"
#include "LzFind.h"

#define SHIM_LZMA_MATCH_LEN_MAX 273

static void *shim_alloc(ISzAllocPtr p, size_t size) {
    (void)p;
    return malloc(size);
}
static void shim_free(ISzAllocPtr p, void *addr) {
    (void)p;
    free(addr);
}
static const ISzAlloc g_shim_alloc = {shim_alloc, shim_free};

static void shim_init_props(CLzmaEncProps *props, int level, unsigned reduce_size) {
    LzmaEncProps_Init(props);
    props->level = level;
    props->reduceSize = reduce_size;
    LzmaEncProps_Normalize(props);
}

/* Encode src[0..src_len] at the given level/reduce_size (CHD: level=8,
 * reduce_size=hunk_bytes). Produces a raw LZMA stream (no 13-byte header, no end
 * marker). *dst_len is capacity on input, produced length on output.
 * Returns the SRes code (0 == SZ_OK). */
int lzma_sdk_rs_cref_encode(const unsigned char *src, size_t src_len,
                            unsigned char *dst, size_t *dst_len,
                            int level, unsigned reduce_size) {
    CLzmaEncProps props;
    CLzmaEncHandle enc;
    int res;
    SizeT out_len;

    shim_init_props(&props, level, reduce_size);

    enc = LzmaEnc_Create(&g_shim_alloc);
    if (!enc) {
        return SZ_ERROR_MEM;
    }

    res = LzmaEnc_SetProps(enc, &props);
    if (res == SZ_OK) {
        out_len = *dst_len;
        res = LzmaEnc_MemEncode(enc, dst, &out_len, src, src_len,
                                /*writeEndMark=*/0, NULL,
                                &g_shim_alloc, &g_shim_alloc);
        *dst_len = out_len;
    }

    LzmaEnc_Destroy(enc, &g_shim_alloc, &g_shim_alloc);
    return res;
}

/* Write the 5 decoder property bytes for the given level/reduce_size
 * (LzmaEnc_WriteProperties). Returns the SRes code. */
int lzma_sdk_rs_cref_props(unsigned char props5[5], int level, unsigned reduce_size) {
    CLzmaEncProps props;
    CLzmaEncHandle enc;
    int res;
    SizeT sz;

    shim_init_props(&props, level, reduce_size);

    enc = LzmaEnc_Create(&g_shim_alloc);
    if (!enc) {
        return SZ_ERROR_MEM;
    }

    res = LzmaEnc_SetProps(enc, &props);
    if (res == SZ_OK) {
        sz = LZMA_PROPS_SIZE;
        res = LzmaEnc_WriteProperties(enc, props5, &sz);
    }

    LzmaEnc_Destroy(enc, &g_shim_alloc, &g_shim_alloc);
    return res;
}

/* Run the C BT4 match finder over src and dump, per position, the match pairs:
 * out is filled with [numPairs, len0, dist0, len1, dist1, ...] for each position.
 * dist values are 0-based (back-distance minus 1). *out_len receives the count of
 * u32 written. Configured identically to the encoder (dict/fb/mc). */
int lzma_sdk_rs_cref_matchfinder(const unsigned char *src, size_t src_len,
                                 unsigned dict_size, unsigned num_fast_bytes, unsigned mc,
                                 unsigned *out, size_t out_cap, size_t *out_len) {
    CMatchFinder mf;
    IMatchFinder2 vt;
    UInt32 dist[600];
    size_t oi = 0;

    MatchFinder_Construct(&mf);
    mf.btMode = 1;
    mf.numHashBytes = 4;
    mf.cutValue = mc;
    MatchFinder_SET_DIRECT_INPUT_BUF(&mf, src, src_len);
    if (!MatchFinder_Create(&mf, dict_size, 0, num_fast_bytes,
                            SHIM_LZMA_MATCH_LEN_MAX + 1, &g_shim_alloc)) {
        return SZ_ERROR_MEM;
    }
    MatchFinder_CreateVTable(&mf, &vt);
    vt.Init(&mf);

    while (vt.GetNumAvailableBytes(&mf) != 0) {
        UInt32 *end = vt.GetMatches(&mf, dist);
        size_t num = (size_t)(end - dist); /* count of u32 = pairs * 2 */
        size_t i;
        if (oi + 1 + num > out_cap) {
            MatchFinder_Free(&mf, &g_shim_alloc);
            return SZ_ERROR_OUTPUT_EOF;
        }
        out[oi++] = (unsigned)(num / 2);
        for (i = 0; i < num; i++) {
            out[oi++] = dist[i];
        }
    }
    *out_len = oi;
    MatchFinder_Free(&mf, &g_shim_alloc);
    return SZ_OK;
}

/* Decode a raw LZMA stream into exactly out_len bytes, given the 5 props bytes.
 * Returns the SRes code. */
int lzma_sdk_rs_cref_decode(const unsigned char *src, size_t src_len,
                            unsigned char *dst, size_t out_len,
                            const unsigned char props5[5]) {
    SizeT dest_len = out_len;
    SizeT in_len = src_len;
    ELzmaStatus status;

    return LzmaDecode(dst, &dest_len, src, &in_len,
                      props5, LZMA_PROPS_SIZE, LZMA_FINISH_END,
                      &status, &g_shim_alloc);
}
