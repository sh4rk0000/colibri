/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_MD_PSA_H
#define TF_PSA_CRYPTO_MD_PSA_H
#include "tf_psa_crypto_common.h"
#include "mbedtls/md.h"
#include "psa/crypto.h"
int mbedtls_md_error_from_psa(psa_status_t status);
#endif
