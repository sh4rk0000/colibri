/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef MBEDTLS_THREADING_H
#define MBEDTLS_THREADING_H
#include "mbedtls/private_access.h"
#include "tf-psa-crypto/build_info.h"
#include "mbedtls/compat-3-crypto.h"
#include <stdlib.h>
#ifdef __cplusplus
extern "C" {
#endif
#define MBEDTLS_ERR_THREADING_USAGE_ERROR                 -0x001E
#define MBEDTLS_ERR_THREADING_MUTEX_ERROR MBEDTLS_ERR_THREADING_USAGE_ERROR
#if defined(MBEDTLS_THREADING_C)
#if defined(MBEDTLS_THREADING_PTHREAD)
#include <pthread.h>
typedef pthread_mutex_t mbedtls_platform_mutex_t;
typedef pthread_cond_t mbedtls_platform_condition_variable_t;
#endif
#if defined(MBEDTLS_THREADING_ALT)
#include "threading_alt.h"
void mbedtls_threading_set_alt(
    int (*mutex_init)(mbedtls_platform_mutex_t *),
    void (*mutex_destroy)(mbedtls_platform_mutex_t *),
    int (*mutex_lock)(mbedtls_platform_mutex_t *),
    int (*mutex_unlock)(mbedtls_platform_mutex_t *),
    int (*cond_init)(mbedtls_platform_condition_variable_t *),
    void (*cond_destroy)(mbedtls_platform_condition_variable_t *),
    int (*cond_signal)(mbedtls_platform_condition_variable_t *),
    int (*cond_broadcast)(mbedtls_platform_condition_variable_t *),
    int (*cond_wait)(mbedtls_platform_condition_variable_t *,
                     mbedtls_platform_mutex_t *));
void mbedtls_threading_free_alt(void);
#endif
typedef struct mbedtls_threading_mutex_t {
    mbedtls_platform_mutex_t MBEDTLS_PRIVATE(mutex);
    char MBEDTLS_PRIVATE(initialized);
    char MBEDTLS_PRIVATE(state);
} mbedtls_threading_mutex_t;
typedef struct mbedtls_threading_condition_variable_t {
    mbedtls_platform_condition_variable_t MBEDTLS_PRIVATE(cond);
} mbedtls_threading_condition_variable_t;
void mbedtls_mutex_init(mbedtls_threading_mutex_t *mutex);
void mbedtls_mutex_free(mbedtls_threading_mutex_t *mutex);
int mbedtls_mutex_lock(mbedtls_threading_mutex_t *mutex);
int mbedtls_mutex_unlock(mbedtls_threading_mutex_t *mutex);
int mbedtls_condition_variable_init(
    mbedtls_threading_condition_variable_t *cond);
void mbedtls_condition_variable_free(
    mbedtls_threading_condition_variable_t *cond);
int mbedtls_condition_variable_signal(
    mbedtls_threading_condition_variable_t *cond);
int mbedtls_condition_variable_broadcast(
    mbedtls_threading_condition_variable_t *cond);
int mbedtls_condition_variable_wait(
    mbedtls_threading_condition_variable_t *cond,
    mbedtls_threading_mutex_t *mutex);
#if defined(MBEDTLS_FS_IO)
extern mbedtls_threading_mutex_t mbedtls_threading_readdir_mutex;
#endif
#if defined(MBEDTLS_HAVE_TIME_DATE) && !defined(MBEDTLS_PLATFORM_GMTIME_R_ALT)
extern mbedtls_threading_mutex_t mbedtls_threading_gmtime_mutex;
#endif
#endif
#ifdef __cplusplus
}
#endif
#endif
