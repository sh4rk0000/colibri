/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_PKWRITE_H
#define TF_PSA_CRYPTO_PKWRITE_H
#include "tf-psa-crypto/build_info.h"
#include "mbedtls/pk.h"
#if defined(MBEDTLS_PK_HAVE_PRIVATE_HEADER)
#include <mbedtls/private/pk_private.h>
#endif
#include "psa/crypto.h"
#if defined(PSA_WANT_KEY_TYPE_RSA_PUBLIC_KEY)
#define MBEDTLS_PK_RSA_PUB_DER_MAX_BYTES    \
    23 + PSA_KEY_EXPORT_RSA_PUBLIC_KEY_MAX_SIZE(PSA_VENDOR_RSA_MAX_KEY_BITS)
#define MBEDTLS_PK_RSA_PRV_DER_MAX_BYTES    \
    PSA_KEY_EXPORT_RSA_KEY_PAIR_MAX_SIZE(PSA_VENDOR_RSA_MAX_KEY_BITS)
#else
#define MBEDTLS_PK_RSA_PUB_DER_MAX_BYTES   0
#define MBEDTLS_PK_RSA_PRV_DER_MAX_BYTES   0
#endif
#if defined(PSA_WANT_KEY_TYPE_ECC_PUBLIC_KEY)
#define MBEDTLS_PK_ECP_PUB_DER_MAX_BYTES    (29 + \
                                             PSA_KEY_EXPORT_ECC_PUBLIC_KEY_MAX_SIZE( \
                                                 PSA_VENDOR_ECC_MAX_CURVE_BITS))
#define MBEDTLS_PK_ECP_PRV_DER_MAX_BYTES    (8 + \
                                             PSA_KEY_EXPORT_ECC_KEY_PAIR_MAX_SIZE( \
                                                 PSA_VENDOR_ECC_MAX_CURVE_BITS) + \
                                             16 + 4 + \
                                             PSA_KEY_EXPORT_ECC_PUBLIC_KEY_MAX_SIZE( \
                                                 PSA_VENDOR_ECC_MAX_CURVE_BITS))
#else
#define MBEDTLS_PK_ECP_PUB_DER_MAX_BYTES   0
#define MBEDTLS_PK_ECP_PRV_DER_MAX_BYTES   0
#endif
#if (MBEDTLS_PK_RSA_PUB_DER_MAX_BYTES > MBEDTLS_PK_ECP_PUB_DER_MAX_BYTES)
#define MBEDTLS_PK_WRITE_PUBKEY_MAX_SIZE    MBEDTLS_PK_RSA_PUB_DER_MAX_BYTES
#else
#define MBEDTLS_PK_WRITE_PUBKEY_MAX_SIZE    MBEDTLS_PK_ECP_PUB_DER_MAX_BYTES
#endif
#endif
