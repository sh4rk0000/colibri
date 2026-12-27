/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#include "tf_psa_crypto_common.h"
#include <string.h>
#if defined(MBEDTLS_ENTROPY_C)
#include "mbedtls/platform.h"
#include "mbedtls/private/entropy.h"
#include "entropy_poll.h"
#include "mbedtls/private/error_common.h"
#include "mbedtls/private/error_common.h"
#include <psa/crypto_driver_random.h>
#if defined(MBEDTLS_PSA_BUILTIN_GET_ENTROPY) || defined(MBEDTLS_PSA_DRIVER_GET_ENTROPY)
#if defined(MBEDTLS_PSA_DRIVER_GET_ENTROPY) && defined(MBEDTLS_PSA_BUILTIN_GET_ENTROPY)
#error "MBEDTLS_PSA_DRIVER_GET_ENTROPY and MBEDTLS_PSA_BUILTIN_GET_ENTROPY " \
    "are currently incompatible."
#endif
int mbedtls_entropy_poll_platform(void *data, unsigned char *output, size_t len, size_t *olen)
{
    int ret;
    size_t estimate_bits = 0;
    (void) data;
    *olen = len;
    ret = mbedtls_platform_get_entropy(PSA_DRIVER_GET_ENTROPY_FLAGS_NONE,
                                       &estimate_bits, output, len);
    if (ret != 0) {
        return ret;
    }
    if (estimate_bits < (8 * len)) {
        return MBEDTLS_ERR_ENTROPY_SOURCE_FAILED;
    }
    return 0;
}
#endif
#if defined(MBEDTLS_ENTROPY_NV_SEED)
int mbedtls_nv_seed_poll(void *data,
                         unsigned char *output, size_t len, size_t *olen)
{
    unsigned char buf[MBEDTLS_ENTROPY_BLOCK_SIZE];
    size_t use_len = MBEDTLS_ENTROPY_BLOCK_SIZE;
    ((void) data);
    memset(buf, 0, MBEDTLS_ENTROPY_BLOCK_SIZE);
    if (mbedtls_nv_seed_read(buf, MBEDTLS_ENTROPY_BLOCK_SIZE) < 0) {
        return MBEDTLS_ERR_ENTROPY_SOURCE_FAILED;
    }
    if (len < use_len) {
        use_len = len;
    }
    memcpy(output, buf, use_len);
    *olen = use_len;
    return 0;
}
#endif
#endif
