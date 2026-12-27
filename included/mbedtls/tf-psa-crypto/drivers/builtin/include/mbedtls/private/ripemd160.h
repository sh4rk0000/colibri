/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_MBEDTLS_PRIVATE_RIPEMD160_H
#define TF_PSA_CRYPTO_MBEDTLS_PRIVATE_RIPEMD160_H
#include "mbedtls/private_access.h"
#include "tf-psa-crypto/build_info.h"
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct mbedtls_ripemd160_context {
    uint32_t MBEDTLS_PRIVATE(total)[2];
    uint32_t MBEDTLS_PRIVATE(state)[5];
    unsigned char MBEDTLS_PRIVATE(buffer)[64];
}
mbedtls_ripemd160_context;
#if defined(MBEDTLS_DECLARE_PRIVATE_IDENTIFIERS)
void mbedtls_ripemd160_init(mbedtls_ripemd160_context *ctx);
void mbedtls_ripemd160_free(mbedtls_ripemd160_context *ctx);
void mbedtls_ripemd160_clone(mbedtls_ripemd160_context *dst,
                             const mbedtls_ripemd160_context *src);
int mbedtls_ripemd160_starts(mbedtls_ripemd160_context *ctx);
int mbedtls_ripemd160_update(mbedtls_ripemd160_context *ctx,
                             const unsigned char *input,
                             size_t ilen);
int mbedtls_ripemd160_finish(mbedtls_ripemd160_context *ctx,
                             unsigned char output[20]);
int mbedtls_ripemd160(const unsigned char *input,
                      size_t ilen,
                      unsigned char output[20]);
#if defined(MBEDTLS_SELF_TEST)
int mbedtls_ripemd160_self_test(int verbose);
#endif
#endif
#ifdef __cplusplus
}
#endif
#endif
