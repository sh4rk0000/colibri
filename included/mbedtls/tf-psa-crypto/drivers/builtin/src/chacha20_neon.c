/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#include "tf_psa_crypto_common.h"
#include "chacha20_neon.h"
#if defined(MBEDTLS_CHACHA20_C) && (MBEDTLS_CHACHA20_NEON_MULTIBLOCK != 0)
#include "mbedtls/private/chacha20.h"
#include "mbedtls/platform_util.h"
#include "mbedtls/private/error_common.h"
#include <stddef.h>
#include <string.h>
#include "mbedtls/platform.h"
#define CHACHA20_CTR_INDEX (12U)
#define CHACHA20_MAX_BLOCKS UINT32_MAX
#define CHACHA20_COUNTER_EXHAUSTED (MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES + 1U)
typedef struct {
    uint32x4_t a, b, c, d;
} chacha20_neon_regs_t;
static inline uint32x4_t chacha20_neon_vrotlq_16_u32(uint32x4_t v)
{
    return vreinterpretq_u32_u16(vrev32q_u16(vreinterpretq_u16_u32(v)));
}
static inline uint32x4_t chacha20_neon_vrotlq_12_u32(uint32x4_t v)
{
    uint32x4_t x = vshlq_n_u32(v, 12);
    return vsriq_n_u32(x, v, 20);
}
static inline uint32x4_t chacha20_neon_vrotlq_8_u32(uint32x4_t v)
{
    uint32x4_t result;
#if defined(MBEDTLS_ARCH_IS_ARM64)
    const uint8_t    idx_rotl8[16] = { 3, 0, 1, 2, 7, 4, 5, 6, 11, 8, 9, 10, 15, 12, 13, 14 };
    const uint8x16_t vrotl8_tbl = vld1q_u8(idx_rotl8);
    result = vreinterpretq_u32_u8(vqtbl1q_u8(vreinterpretq_u8_u32(v), vrotl8_tbl));
#else
    uint32x4_t a = vshlq_n_u32(v, 8);
    result = vsriq_n_u32(a, v, 24);
#endif
    return result;
}
static inline uint32x4_t chacha20_neon_vrotlq_7_u32(uint32x4_t v)
{
    uint32x4_t x = vshlq_n_u32(v, 7);
    return vsriq_n_u32(x, v, 25);
}
static inline uint32x4_t chacha20_neon_inc_counter(uint32x4_t v)
{
    uint32x4_t counter_increment = vcombine_u32(vcreate_u32(1), vdup_n_u32(0));
    return vaddq_u32(v, counter_increment);
}
static inline chacha20_neon_regs_t chacha20_neon_singlepass(chacha20_neon_regs_t r)
{
    for (unsigned i = 0; i < 2; i++) {
        r.a = vaddq_u32(r.a, r.b);
        r.d = veorq_u32(r.d, r.a);
        r.d = chacha20_neon_vrotlq_16_u32(r.d);
        r.c = vaddq_u32(r.c, r.d);
        r.b = veorq_u32(r.b, r.c);
        r.b = chacha20_neon_vrotlq_12_u32(r.b);
        r.a = vaddq_u32(r.a, r.b);
        r.d = veorq_u32(r.d, r.a);
        r.d = chacha20_neon_vrotlq_8_u32(r.d);
        r.c = vaddq_u32(r.c, r.d);
        r.b = veorq_u32(r.b, r.c);
        r.b = chacha20_neon_vrotlq_7_u32(r.b);
        r.c = vextq_u32(r.c, r.c, 2);
        if (i == 0) {
            r.b = vextq_u32(r.b, r.b, 1);
            r.d = vextq_u32(r.d, r.d, 3);
        } else {
            r.b = vextq_u32(r.b, r.b, 3);
            r.d = vextq_u32(r.d, r.d, 1);
        }
    }
    return r;
}
static inline void chacha20_neon_finish_block(chacha20_neon_regs_t r,
                                              chacha20_neon_regs_t r_original,
                                              uint8_t **output,
                                              const uint8_t **input)
{
    const uint8_t *i = *input;
    uint8_t       *o = *output;
    r.a = vaddq_u32(r.a, r_original.a);
    r.b = vaddq_u32(r.b, r_original.b);
    r.c = vaddq_u32(r.c, r_original.c);
    r.d = vaddq_u32(r.d, r_original.d);
    vst1q_u8(o + 0,  veorq_u8(vld1q_u8(i + 0),  vreinterpretq_u8_u32(r.a)));
    vst1q_u8(o + 16, veorq_u8(vld1q_u8(i + 16), vreinterpretq_u8_u32(r.b)));
    vst1q_u8(o + 32, veorq_u8(vld1q_u8(i + 32), vreinterpretq_u8_u32(r.c)));
    vst1q_u8(o + 48, veorq_u8(vld1q_u8(i + 48), vreinterpretq_u8_u32(r.d)));
    *input  = i + MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES;
    *output = o + MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES;
}
MBEDTLS_OPTIMIZE_FOR_PERFORMANCE
static inline uint32x4_t chacha20_neon_blocks(chacha20_neon_regs_t r_original,
                                              uint8_t *output,
                                              const uint8_t *input,
                                              size_t blocks)
{
    for (;;) {
        chacha20_neon_regs_t r[6];
        r[0] = r_original;
        r[1] = r_original;
        r[2] = r_original;
        r[3] = r_original;
        r[4] = r_original;
        r[5] = r_original;
        r[1].d = chacha20_neon_inc_counter(r[0].d);
        r[2].d = chacha20_neon_inc_counter(r[1].d);
        r[3].d = chacha20_neon_inc_counter(r[2].d);
        r[4].d = chacha20_neon_inc_counter(r[3].d);
        r[5].d = chacha20_neon_inc_counter(r[4].d);
        for (unsigned i = 0; i < 10; i++) {
            r[0] = chacha20_neon_singlepass(r[0]);
            r[1] = chacha20_neon_singlepass(r[1]);
            r[2] = chacha20_neon_singlepass(r[2]);
            r[3] = chacha20_neon_singlepass(r[3]);
            r[4] = chacha20_neon_singlepass(r[4]);
            r[5] = chacha20_neon_singlepass(r[5]);
        }
        chacha20_neon_finish_block(r[0], r_original, &output, &input);
        r_original.d = chacha20_neon_inc_counter(r_original.d);
        if (--blocks == 0) {
            return r_original.d;
        }
#if MBEDTLS_CHACHA20_NEON_MULTIBLOCK >= 2
        chacha20_neon_finish_block(r[1], r_original, &output, &input);
        r_original.d = chacha20_neon_inc_counter(r_original.d);
        if (--blocks == 0) {
            return r_original.d;
        }
#endif
#if MBEDTLS_CHACHA20_NEON_MULTIBLOCK >= 3
        chacha20_neon_finish_block(r[2], r_original, &output, &input);
        r_original.d = chacha20_neon_inc_counter(r_original.d);
        if (--blocks == 0) {
            return r_original.d;
        }
#endif
#if MBEDTLS_CHACHA20_NEON_MULTIBLOCK >= 4
        chacha20_neon_finish_block(r[3], r_original, &output, &input);
        r_original.d = chacha20_neon_inc_counter(r_original.d);
        if (--blocks == 0) {
            return r_original.d;
        }
#endif
#if MBEDTLS_CHACHA20_NEON_MULTIBLOCK >= 5
        chacha20_neon_finish_block(r[4], r_original, &output, &input);
        r_original.d = chacha20_neon_inc_counter(r_original.d);
        if (--blocks == 0) {
            return r_original.d;
        }
#endif
#if MBEDTLS_CHACHA20_NEON_MULTIBLOCK >= 6
        chacha20_neon_finish_block(r[5], r_original, &output, &input);
        r_original.d = chacha20_neon_inc_counter(r_original.d);
        if (--blocks == 0) {
            return r_original.d;
        }
#endif
    }
}
int mbedtls_chacha20_update(mbedtls_chacha20_context *ctx,
                            size_t size,
                            const unsigned char *input,
                            unsigned char *output)
{
    size_t offset = 0U;
    int ret = MBEDTLS_ERR_ERROR_CORRUPTION_DETECTED;
    size_t blocks = 0U;
    size_t partial_block_size = 0U;
    int final_counter_block = 0;
    ret = mbedtls_chacha20_check_counter_wrap(ctx, size);
    if (ret != 0) {
        return ret;
    }
    while (ctx->keystream_bytes_used < MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES && size > 0) {
        output[offset] = input[offset]
                         ^ ctx->keystream8[ctx->keystream_bytes_used];
        ctx->keystream_bytes_used++;
        offset++;
        size--;
        if (ctx->keystream_bytes_used == MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES &&
            ctx->state[CHACHA20_CTR_INDEX] == 0U) {
            ctx->keystream_bytes_used = CHACHA20_COUNTER_EXHAUSTED;
        }
    }
    blocks = size / MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES;
    partial_block_size = size % MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES;
    if (blocks != 0U || partial_block_size != 0U) {
        uint64_t generated_blocks = (uint64_t) blocks;
        if (partial_block_size != 0U) {
            generated_blocks++;
        }
        final_counter_block =
            generated_blocks - 1U ==
            (uint64_t) CHACHA20_MAX_BLOCKS - ctx->state[CHACHA20_CTR_INDEX];
    }
    chacha20_neon_regs_t state;
    state.a = vld1q_u32(&ctx->state[0]);
    state.b = vld1q_u32(&ctx->state[4]);
    state.c = vld1q_u32(&ctx->state[8]);
    state.d = vld1q_u32(&ctx->state[12]);
    if (blocks != 0U) {
        state.d = chacha20_neon_blocks(state, output + offset, input + offset, blocks);
        offset += MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES * blocks;
        size   -= MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES * blocks;
    }
    if (size > 0U) {
        memset(ctx->keystream8, 0, MBEDTLS_CHACHA20_BLOCK_SIZE_BYTES);
        state.d = chacha20_neon_blocks(state, ctx->keystream8, ctx->keystream8, 1);
        mbedtls_xor_no_simd(output + offset, input + offset, ctx->keystream8, size);
        ctx->keystream_bytes_used = size;
    }
    if (final_counter_block && partial_block_size == 0U) {
        ctx->keystream_bytes_used = CHACHA20_COUNTER_EXHAUSTED;
    }
    vst1q_u32(&ctx->state[12], state.d);
    return 0;
}
#endif
