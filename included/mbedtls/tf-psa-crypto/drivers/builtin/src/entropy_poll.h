/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_ENTROPY_POLL_H
#define TF_PSA_CRYPTO_ENTROPY_POLL_H
#include "tf-psa-crypto/build_info.h"
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
#define MBEDTLS_ENTROPY_POLL_PLATFORM_MIN        32
int mbedtls_entropy_poll_platform(void *data, unsigned char *output, size_t len, size_t *olen);
#if defined(MBEDTLS_ENTROPY_NV_SEED)
int mbedtls_nv_seed_poll(void *data,
                         unsigned char *output, size_t len, size_t *olen);
#endif
#ifdef __cplusplus
}
#endif
#endif
