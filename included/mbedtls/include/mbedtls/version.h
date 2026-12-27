/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef MBEDTLS_VERSION_H
#define MBEDTLS_VERSION_H
#include "mbedtls/build_info.h"
#if defined(MBEDTLS_VERSION_C)
#ifdef __cplusplus
extern "C" {
#endif
unsigned int mbedtls_version_get_number(void);
const char *mbedtls_version_get_string(void);
const char *mbedtls_version_get_string_full(void);
int mbedtls_version_check_feature(const char *feature);
#ifdef __cplusplus
}
#endif
#endif
#endif
