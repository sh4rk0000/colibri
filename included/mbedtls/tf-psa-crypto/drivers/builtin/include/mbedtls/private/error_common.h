/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_MBEDTLS_PRIVATE_ERROR_COMMON_H
#define TF_PSA_CRYPTO_MBEDTLS_PRIVATE_ERROR_COMMON_H
#include "tf-psa-crypto/build_info.h"
#include <psa/crypto_values.h>
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
#define MBEDTLS_ERR_ERROR_GENERIC_ERROR       PSA_ERROR_GENERIC_ERROR
#define MBEDTLS_ERR_ERROR_CORRUPTION_DETECTED PSA_ERROR_CORRUPTION_DETECTED
#define MBEDTLS_ERR_PLATFORM_HW_ACCEL_FAILED     PSA_ERROR_HARDWARE_FAILURE
#define MBEDTLS_ERR_PLATFORM_FEATURE_UNSUPPORTED PSA_ERROR_NOT_SUPPORTED
#define MBEDTLS_ERROR_ADD(high, low) \
    mbedtls_error_add(high, low)
static inline int mbedtls_error_add(int high, int low)
{
    return low ? low : high;
}
#ifdef __cplusplus
}
#endif
#endif
