/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_MBEDTLS_PRIVATE_SHA3_H
#define TF_PSA_CRYPTO_MBEDTLS_PRIVATE_SHA3_H
#include "mbedtls/private_access.h"
#include "tf-psa-crypto/build_info.h"
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
#define MBEDTLS_ERR_SHA3_BAD_INPUT_DATA                 PSA_ERROR_INVALID_ARGUMENT
#if defined(MBEDTLS_DECLARE_PRIVATE_IDENTIFIERS)
typedef enum {
    MBEDTLS_SHA3_NONE = 0,
    MBEDTLS_SHA3_224,
    MBEDTLS_SHA3_256,
    MBEDTLS_SHA3_384,
    MBEDTLS_SHA3_512,
    MBEDTLS_SHA3_SHAKE128,
    MBEDTLS_SHA3_SHAKE256,
} mbedtls_sha3_id;
#endif
typedef struct {
    uint64_t MBEDTLS_PRIVATE(state[25]);
    uint32_t MBEDTLS_PRIVATE(index);
    uint16_t MBEDTLS_PRIVATE(olen);
    uint16_t MBEDTLS_PRIVATE(max_block_size);
    uint8_t MBEDTLS_PRIVATE(finished);
}
mbedtls_sha3_context;
#if defined(MBEDTLS_DECLARE_PRIVATE_IDENTIFIERS)
void mbedtls_sha3_init(mbedtls_sha3_context *ctx);
void mbedtls_sha3_free(mbedtls_sha3_context *ctx);
void mbedtls_sha3_clone(mbedtls_sha3_context *dst,
                        const mbedtls_sha3_context *src);
int mbedtls_sha3_starts(mbedtls_sha3_context *ctx, mbedtls_sha3_id id);
int mbedtls_sha3_update(mbedtls_sha3_context *ctx,
                        const uint8_t *input,
                        size_t ilen);
int mbedtls_sha3_finish(mbedtls_sha3_context *ctx,
                        uint8_t *output, size_t olen);
int mbedtls_sha3(mbedtls_sha3_id id, const uint8_t *input,
                 size_t ilen,
                 uint8_t *output,
                 size_t olen);
#if defined(MBEDTLS_SELF_TEST)
int mbedtls_sha3_self_test(int verbose);
#endif
#endif
#ifdef __cplusplus
}
#endif
#endif
