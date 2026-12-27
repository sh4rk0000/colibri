/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef PSA_CRYPTO_COMPAT_H
#define PSA_CRYPTO_COMPAT_H
#ifdef __cplusplus
extern "C" {
#endif
int psa_can_do_hash(psa_algorithm_t hash_alg);
#define PSA_KEY_TYPE_DES ((psa_key_type_t) 0x2301)
#define PSA_ALG_JPAKE_BETA PSA_ALG_JPAKE_BASE
#if !defined(MBEDTLS_DEPRECATED_REMOVED)
#define PSA_EXPORT_KEY_PAIR_OR_PUBLIC_MAX_SIZE \
    ((size_t) MBEDTLS_DEPRECATED_NUMERIC_CONSTANT(PSA_EXPORT_ASYMMETRIC_KEY_MAX_SIZE))
#endif
#ifdef __cplusplus
}
#endif
#endif
