/* Mbed TLS 4.1.2, changed for Colibri: only without its comments, see update.py.
   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */
#ifndef TF_PSA_CRYPTO_PK_WRAP_H
#define TF_PSA_CRYPTO_PK_WRAP_H
#include "tf-psa-crypto/build_info.h"
#include "mbedtls/pk.h"
#if defined(MBEDTLS_PK_HAVE_PRIVATE_HEADER)
#include <mbedtls/private/pk_private.h>
#endif
#include "psa/crypto.h"
typedef enum {
    MBEDTLS_PK_RS_OP_VERIFY,
    MBEDTLS_PK_RS_OP_SIGN,
} mbedtls_pk_rs_op_t;
typedef struct {
    mbedtls_pk_rs_op_t op_type;
    void *op;
    mbedtls_svc_key_id_t pub_id;
} mbedtls_pk_psa_restartable_ctx_t;
struct mbedtls_pk_info_t {
    mbedtls_pk_type_t type;
    const char *name;
    int (*can_do)(mbedtls_pk_type_t type);
    int (*verify_func)(mbedtls_pk_context *pk, mbedtls_md_type_t md_alg,
                       const unsigned char *hash, size_t hash_len,
                       const unsigned char *sig, size_t sig_len);
    int (*sign_func)(mbedtls_pk_context *pk, mbedtls_md_type_t md_alg,
                     const unsigned char *hash, size_t hash_len,
                     unsigned char *sig, size_t sig_size, size_t *sig_len);
#if defined(MBEDTLS_ECP_RESTARTABLE)
    int (*verify_rs_func)(mbedtls_pk_context *pk, mbedtls_md_type_t md_alg,
                          const unsigned char *hash, size_t hash_len,
                          const unsigned char *sig, size_t sig_len,
                          void *rs_ctx);
    int (*sign_rs_func)(mbedtls_pk_context *pk, mbedtls_md_type_t md_alg,
                        const unsigned char *hash, size_t hash_len,
                        unsigned char *sig, size_t sig_size, size_t *sig_len,
                        void *rs_ctx);
#endif
#if defined(MBEDTLS_ECP_RESTARTABLE)
    void *(*rs_alloc_func)(mbedtls_pk_rs_op_t op_type);
    void (*rs_free_func)(void *rs_ctx);
#endif
};
#if defined(PSA_WANT_KEY_TYPE_RSA_PUBLIC_KEY)
extern const mbedtls_pk_info_t mbedtls_rsa_info;
#endif
#if defined(PSA_WANT_KEY_TYPE_ECC_PUBLIC_KEY)
extern const mbedtls_pk_info_t mbedtls_eckey_info;
extern const mbedtls_pk_info_t mbedtls_eckeydh_info;
#endif
#if defined(PSA_HAVE_ALG_SOME_ECDSA)
extern const mbedtls_pk_info_t mbedtls_ecdsa_info;
#endif
extern const mbedtls_pk_info_t mbedtls_ecdsa_opaque_info;
extern const mbedtls_pk_info_t mbedtls_rsa_opaque_info;
#if defined(PSA_WANT_KEY_TYPE_RSA_PUBLIC_KEY)
int mbedtls_pk_psa_rsa_sign_ext(psa_algorithm_t psa_alg_md,
                                mbedtls_pk_context *pk,
                                const unsigned char *hash, size_t hash_len,
                                unsigned char *sig, size_t sig_size,
                                size_t *sig_len);
#endif
#endif
