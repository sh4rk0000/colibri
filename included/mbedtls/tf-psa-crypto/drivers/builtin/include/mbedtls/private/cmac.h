/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_MBEDTLS_PRIVATE_CMAC_H
#define TF_PSA_CRYPTO_MBEDTLS_PRIVATE_CMAC_H
#include "mbedtls/private_access.h"
#include "tf-psa-crypto/build_info.h"
#include "mbedtls/private/cipher.h"
#ifdef __cplusplus
extern "C" {
#endif
#if defined(MBEDTLS_DECLARE_PRIVATE_IDENTIFIERS)
#define MBEDTLS_AES_BLOCK_SIZE          16
#define MBEDTLS_DES3_BLOCK_SIZE         8
#if defined(MBEDTLS_AES_C)
#define MBEDTLS_CMAC_MAX_BLOCK_SIZE      16
#else
#define MBEDTLS_CMAC_MAX_BLOCK_SIZE      8
#endif
#endif
#if defined(MBEDTLS_DECLARE_PRIVATE_IDENTIFIERS)
struct mbedtls_cmac_context_t {
    unsigned char       MBEDTLS_PRIVATE(state)[MBEDTLS_CMAC_MAX_BLOCK_SIZE];
    unsigned char       MBEDTLS_PRIVATE(unprocessed_block)[MBEDTLS_CMAC_MAX_BLOCK_SIZE];
    size_t              MBEDTLS_PRIVATE(unprocessed_len);
};
int mbedtls_cipher_cmac_starts(mbedtls_cipher_context_t *ctx,
                               const unsigned char *key, size_t keybits);
int mbedtls_cipher_cmac_update(mbedtls_cipher_context_t *ctx,
                               const unsigned char *input, size_t ilen);
int mbedtls_cipher_cmac_finish(mbedtls_cipher_context_t *ctx,
                               unsigned char *output);
int mbedtls_cipher_cmac_reset(mbedtls_cipher_context_t *ctx);
int mbedtls_cipher_cmac(const mbedtls_cipher_info_t *cipher_info,
                        const unsigned char *key, size_t keylen,
                        const unsigned char *input, size_t ilen,
                        unsigned char *output);
#if defined(MBEDTLS_AES_C)
int mbedtls_aes_cmac_prf_128(const unsigned char *key, size_t key_len,
                             const unsigned char *input, size_t in_len,
                             unsigned char output[16]);
#endif
#if defined(MBEDTLS_SELF_TEST) && defined(MBEDTLS_AES_C)
int mbedtls_cmac_self_test(int verbose);
#endif
#endif
#ifdef __cplusplus
}
#endif
#endif
