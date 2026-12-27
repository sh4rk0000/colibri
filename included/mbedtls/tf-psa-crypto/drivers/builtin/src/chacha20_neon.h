/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_CHACHA20_NEON_H
#define TF_PSA_CRYPTO_CHACHA20_NEON_H
#include "tf_psa_crypto_common.h"
#if !defined(MBEDTLS_HAVE_NEON_INTRINSICS)
    #define MBEDTLS_CHACHA20_NEON_MULTIBLOCK 0
#elif !defined(MBEDTLS_CHACHA20_NEON_MULTIBLOCK)
#if defined(MBEDTLS_ARCH_IS_THUMB)
    #if defined(MBEDTLS_COMPILER_IS_GCC)
        #define MBEDTLS_CHACHA20_NEON_MULTIBLOCK 1
    #else
        #define MBEDTLS_CHACHA20_NEON_MULTIBLOCK 2
    #endif
#elif defined(MBEDTLS_ARCH_IS_ARM64)
    #define MBEDTLS_CHACHA20_NEON_MULTIBLOCK 3
#else
    #if defined(MBEDTLS_COMPILER_IS_GCC)
        #define MBEDTLS_CHACHA20_NEON_MULTIBLOCK 2
    #else
        #define MBEDTLS_CHACHA20_NEON_MULTIBLOCK 3
    #endif
#endif
#endif
#endif
