// The https of `web.serve_https`. This file is compiled apart, with Mbed TLS (see src/https.rs), and
// only for programs that ask for it. web.c knows the few functions here, and nothing of Mbed TLS.
#include <mbedtls/oid.h>
#include <mbedtls/pem.h>
#include <mbedtls/ssl.h>
#include <mbedtls/x509_crt.h>
#include <psa/crypto.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef struct { // a certificate with its key; it stays until the last visitor who uses it has left
    int users;
    mbedtls_ssl_config conf;
    mbedtls_x509_crt crt;
    mbedtls_pk_context key;
} Keys;
typedef int64_t Move(int64_t who, char *p, size_t n); // as in web.c, with a socket: how many bytes, 0 the end, -1 later, -2 broken
typedef struct {
    mbedtls_ssl_context ssl;
    Keys *keys;
    int64_t who;
    Move *put, *take;
    size_t again;
} Tls;

void https_keys_free(void *p) {
    Keys *k = p;
    if (!k || --k->users) return;
    mbedtls_ssl_config_free(&k->conf);
    mbedtls_x509_crt_free(&k->crt);
    mbedtls_pk_free(&k->key);
    free(k);
}
// 0, or what is wrong: 1 the certificate, 2 the key, 3 the key has a password, 4 they are not together, 5 something else.
// The texts end with a 0, which counts in the sizes.
int https_keys(void **to, const char *crt, size_t crt_n, const char *key, size_t key_n) {
    static const char *names[] = {"http/1.1", NULL};
    *to = NULL;
    if (psa_crypto_init()) return 5;
    Keys *k = calloc(1, sizeof *k);
    if (!k) return 5;
    k->users = 1;
    mbedtls_ssl_config_init(&k->conf);
    mbedtls_x509_crt_init(&k->crt);
    mbedtls_pk_init(&k->key);
    int bad = 0;
    if (mbedtls_x509_crt_parse(&k->crt, (const unsigned char *)crt, crt_n)) bad = 1;
    else if (strstr(key, "ENCRYPTED")) bad = 3;
    else if (mbedtls_pk_parse_key(&k->key, (const unsigned char *)key, key_n, NULL, 0)) bad = 2;
    else if (mbedtls_pk_check_pair(&k->crt.pk, &k->key)) bad = 4;
    else if (mbedtls_ssl_config_defaults(&k->conf, MBEDTLS_SSL_IS_SERVER, MBEDTLS_SSL_TRANSPORT_STREAM, MBEDTLS_SSL_PRESET_DEFAULT)
             || mbedtls_ssl_conf_own_cert(&k->conf, &k->crt, &k->key) || mbedtls_ssl_conf_alpn_protocols(&k->conf, names)) bad = 5;
    mbedtls_ssl_conf_min_tls_version(&k->conf, MBEDTLS_SSL_VERSION_TLS1_2);
    if (bad) https_keys_free(k);
    else *to = k;
    return bad;
}
static void date_in(char *b, int64_t days) { // 20270131235959
    time_t t = time(NULL) + (time_t)(days * 86400);
    struct tm *g = gmtime(&t);
    if (!g || strftime(b, 16, "%Y%m%d%H%M%S", g) != 14) strcpy(b, "20260101000000");
}
// Does the certificate end in less than so many days?
int https_ends(void *keys, int days) {
    char now[16], end[80];
    mbedtls_x509_time *t = &((Keys *)keys)->crt.valid_to;
    date_in(now, days);
    snprintf(end, sizeof end, "%04d%02d%02d%02d%02d%02d", t->year, t->mon, t->day, t->hour, t->min, t->sec);
    return strcmp(end, now) < 0;
}

#define OURS "CN=localhost,O=Colibri test"
int https_ours(void *keys) { // was it made by https_make?
    char name[100];
    return mbedtls_x509_dn_gets(name, sizeof name, &((Keys *)keys)->crt.subject) > 0 && strstr(name, "O=Colibri test") != NULL;
}
// A certificate for this computer only. It signs itself, so browsers warn; and it can't sign others.
int https_make(char *crt, char *key, size_t room) {
    if (psa_crypto_init()) return 0;
    static unsigned char here[] = {127, 0, 0, 1}, here6[16] = {[15] = 1};
    mbedtls_x509_san_list six = {.node.type = MBEDTLS_X509_SAN_IP_ADDRESS, .node.san.unstructured_name = {.p = here6, .len = 16}};
    mbedtls_x509_san_list four = {.node.type = MBEDTLS_X509_SAN_IP_ADDRESS, .node.san.unstructured_name = {.p = here, .len = 4}, .next = &six};
    mbedtls_x509_san_list name = {.node.type = MBEDTLS_X509_SAN_DNS_NAME, .node.san.unstructured_name = {.p = (unsigned char *)"localhost", .len = 9}, .next = &four};
    mbedtls_asn1_sequence use = {.buf = {.tag = MBEDTLS_ASN1_OID, .p = (unsigned char *)MBEDTLS_OID_SERVER_AUTH, .len = sizeof MBEDTLS_OID_SERVER_AUTH - 1}};
    psa_key_attributes_t a = PSA_KEY_ATTRIBUTES_INIT;
    psa_set_key_type(&a, PSA_KEY_TYPE_ECC_KEY_PAIR(PSA_ECC_FAMILY_SECP_R1));
    psa_set_key_bits(&a, 256);
    psa_set_key_usage_flags(&a, PSA_KEY_USAGE_EXPORT | PSA_KEY_USAGE_SIGN_HASH);
    psa_set_key_algorithm(&a, PSA_ALG_ECDSA(PSA_ALG_SHA_256));
    mbedtls_svc_key_id_t id = MBEDTLS_SVC_KEY_ID_INIT;
    mbedtls_pk_context pk;
    mbedtls_x509write_cert c;
    mbedtls_pk_init(&pk);
    mbedtls_x509write_crt_init(&c);
    unsigned char serial[16];
    char from[16], to[16];
    date_in(from, -1);
    date_in(to, 365);
    int bad = psa_generate_key(&a, &id) || mbedtls_pk_copy_from_psa(id, &pk) || psa_generate_random(serial, sizeof serial);
    serial[0] = (serial[0] & 0x3F) | 0x40; // a number above zero, always as long
    mbedtls_x509write_crt_set_version(&c, MBEDTLS_X509_CRT_VERSION_3);
    mbedtls_x509write_crt_set_md_alg(&c, MBEDTLS_MD_SHA256);
    mbedtls_x509write_crt_set_subject_key(&c, &pk);
    mbedtls_x509write_crt_set_issuer_key(&c, &pk);
    bad = bad || mbedtls_x509write_crt_set_serial_raw(&c, serial, sizeof serial) || mbedtls_x509write_crt_set_validity(&c, from, to)
          || mbedtls_x509write_crt_set_subject_name(&c, OURS) || mbedtls_x509write_crt_set_issuer_name(&c, OURS)
          || mbedtls_x509write_crt_set_basic_constraints(&c, 0, 0) || mbedtls_x509write_crt_set_subject_alternative_name(&c, &name)
          || mbedtls_x509write_crt_set_key_usage(&c, MBEDTLS_X509_KU_DIGITAL_SIGNATURE) || mbedtls_x509write_crt_set_ext_key_usage(&c, &use)
          || mbedtls_x509write_crt_pem(&c, (unsigned char *)crt, room) || mbedtls_pk_write_key_pem(&pk, (unsigned char *)key, room);
    mbedtls_x509write_crt_free(&c);
    mbedtls_pk_free(&pk);
    psa_destroy_key(id);
    return !bad;
}

static int tls_put(void *p, const unsigned char *b, size_t n) {
    int64_t k = ((Tls *)p)->put(((Tls *)p)->who, (char *)b, n);
    return k > 0 ? (int)k : k == -1 ? MBEDTLS_ERR_SSL_WANT_WRITE : MBEDTLS_ERR_SSL_CONN_EOF;
}
static int tls_take(void *p, unsigned char *b, size_t n) {
    int64_t k = ((Tls *)p)->take(((Tls *)p)->who, (char *)b, n);
    return k >= 0 ? (int)k : k == -1 ? MBEDTLS_ERR_SSL_WANT_READ : MBEDTLS_ERR_SSL_CONN_EOF;
}
void https_free(void *p) {
    Tls *t = p;
    if (!t) return;
    mbedtls_ssl_free(&t->ssl);
    https_keys_free(t->keys);
    free(t);
}
void *https_new(void *keys, int64_t who, Move *put, Move *take) { // NULL: no memory left
    Tls *t = calloc(1, sizeof *t);
    if (!t) return NULL;
    mbedtls_ssl_init(&t->ssl);
    t->keys = keys;
    t->keys->users++;
    t->who = who;
    t->put = put;
    t->take = take;
    if (mbedtls_ssl_setup(&t->ssl, &t->keys->conf)) {
        https_free(t);
        return NULL;
    }
    mbedtls_ssl_set_bio(&t->ssl, t, tls_put, tls_take, NULL);
    return t;
}
// The first messages, where both sides agree on a secret. 0: done, 1: waits to read, 2: waits to write, -1: it failed.
int https_hello(void *p) {
    int r = mbedtls_ssl_handshake(&((Tls *)p)->ssl);
    return !r ? 0 : r == MBEDTLS_ERR_SSL_WANT_READ ? 1 : r == MBEDTLS_ERR_SSL_WANT_WRITE ? 2 : -1;
}
int64_t https_take(void *p, char *b, size_t n) {
    int r = mbedtls_ssl_read(&((Tls *)p)->ssl, (unsigned char *)b, n);
    if (r >= 0) return r;
    return r == MBEDTLS_ERR_SSL_WANT_READ || r == MBEDTLS_ERR_SSL_WANT_WRITE ? -1 : r == MBEDTLS_ERR_SSL_PEER_CLOSE_NOTIFY || r == MBEDTLS_ERR_SSL_CONN_EOF ? 0 : -2;
}
int64_t https_put(void *p, const char *b, size_t n) {
    Tls *t = p;
    if (t->again) n = t->again; // these bytes are already in its memory, it only has to finish
    else if (n > 16384) n = 16384;
    int r = mbedtls_ssl_write(&t->ssl, (const unsigned char *)b, n);
    t->again = r == MBEDTLS_ERR_SSL_WANT_WRITE || r == MBEDTLS_ERR_SSL_WANT_READ ? n : 0;
    return r > 0 ? r : t->again ? -1 : -2;
}
void https_bye(void *p) { mbedtls_ssl_close_notify(&((Tls *)p)->ssl); }
