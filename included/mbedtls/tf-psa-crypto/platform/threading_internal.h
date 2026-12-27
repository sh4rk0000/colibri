/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_THREADING_INTERNAL_H
#define TF_PSA_CRYPTO_THREADING_INTERNAL_H
#include "tf_psa_crypto_common.h"
#include <mbedtls/threading.h>
#define MBEDTLS_THREADING_INTERNAL_VERSION 0x04000001
#if defined(MBEDTLS_THREADING_C)
extern int (*mbedtls_mutex_init_ptr)(mbedtls_platform_mutex_t *mutex);
extern void (*mbedtls_mutex_free_ptr)(mbedtls_platform_mutex_t *mutex);
extern int (*mbedtls_mutex_lock_ptr)(mbedtls_platform_mutex_t *mutex);
extern int (*mbedtls_mutex_unlock_ptr)(mbedtls_platform_mutex_t *mutex);
#if defined(MBEDTLS_PSA_CRYPTO_C)
extern mbedtls_threading_mutex_t mbedtls_threading_key_slot_mutex;
extern mbedtls_threading_mutex_t mbedtls_threading_psa_globaldata_mutex;
extern mbedtls_threading_mutex_t mbedtls_threading_psa_rngdata_mutex;
#endif
#endif
#endif
