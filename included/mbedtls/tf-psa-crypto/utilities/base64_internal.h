/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_BASE64_INTERNAL_H
#define TF_PSA_CRYPTO_BASE64_INTERNAL_H
#include "tf_psa_crypto_common.h"
#if defined(MBEDTLS_TEST_HOOKS)
unsigned char mbedtls_ct_base64_enc_char(unsigned char value);
signed char mbedtls_ct_base64_dec_value(unsigned char c);
#endif
#endif
