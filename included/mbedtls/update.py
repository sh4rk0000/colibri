#!/usr/bin/env python3
"""Makes included/mbedtls again from an official archive of Mbed TLS:
    python3 included/mbedtls/update.py mbedtls-4.1.2.tar.bz2 THE_SHA256_OF_THE_ARCHIVE
The archive and its sum are on https://github.com/Mbed-TLS/mbedtls/releases. Take the newest of a
branch with long support (see BRANCHES.md there). Only the files that our settings need are kept
(mbedtls_config.h and crypto_config.h, which are ours), without their comments. If the compiler
then misses a file, add it to WANTED. At the end, run `cargo test --release`."""
import hashlib, os, re, shutil, sys, tarfile

WANTED = """
library: ssl_ciphersuites ssl_msg ssl_tls ssl_tls12_server ssl_tls13_generic ssl_tls13_keys ssl_tls13_server
  mps_reader x509 x509_create x509_crt x509_oid x509write x509write_crt
tf-psa-crypto/core: psa_crypto psa_crypto_client psa_crypto_driver_wrappers_no_static psa_crypto_random
  psa_crypto_slot_management psa_util
tf-psa-crypto/platform: platform platform_util
tf-psa-crypto/utilities: asn1parse asn1write base64 constant_time oid pem
tf-psa-crypto/extras: md pk pk_ecc pk_rsa pk_wrap pkparse pkwrite
tf-psa-crypto/drivers/builtin/src: aes aesce aesni bignum bignum_core block_cipher chacha20 chacha20_neon
  chachapoly ctr_drbg ecdsa ecp ecp_curves entropy entropy_poll gcm hmac_drbg poly1305 psa_crypto_aead
  psa_crypto_cipher psa_crypto_ecp psa_crypto_hash psa_crypto_mac psa_crypto_rsa psa_util_internal rsa
  rsa_alt_helpers sha256 sha512
"""
# where the files look for each other; src/https.rs gives the same list to the compiler
FOLDERS = ["library", "include"] + ["tf-psa-crypto/" + f for f in (
    "include", "core", "dispatch", "platform", "utilities", "extras", "drivers/builtin/include", "drivers/builtin/src")]
OURS = {"mbedtls/mbedtls_config.h": "mbedtls_config.h", "psa/crypto_config.h": "crypto_config.h"}
HERE = os.path.dirname(os.path.abspath(__file__))


def without_comments(text):
    text = text.replace("\r\n", "\n")
    word = r'"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|//(?:\\\n|[^\n])*|/\*.*?\*/'
    text = re.sub(word, lambda m: " " if m[0][0] == "/" else m[0], text, flags=re.S)
    out = []
    for l in text.split("\n"):
        if l.strip() or (out and out[-1].endswith("\\")): # after a \ an empty line is the end of a macro
            out.append(l.rstrip())
    return "\n".join(out) + "\n"


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    data = open(sys.argv[1], "rb").read()
    if hashlib.sha256(data).hexdigest() != sys.argv[2].lower():
        sys.exit("This archive is not the official one: its sum is different. Nothing was changed.")
    files, version = {}, ""
    with tarfile.open(sys.argv[1]) as tar:
        for m in tar:
            top, _, name = m.name.partition("/")
            if m.isfile() and (name == "LICENSE" or name.endswith((".c", ".h")) and os.path.dirname(name).startswith(tuple(FOLDERS))):
                files[name] = tar.extractfile(m).read().decode()
                version = top.replace("mbedtls-", "Mbed TLS ")

    todo, kept = [], {}
    for part in re.split(r"\n(?=\S)", WANTED.strip()):
        folder, _, names = part.partition(":")
        todo += [f"{folder}/{n}.c" for n in names.split()]
    sources = sorted(todo)
    while todo:
        name = todo.pop()
        if name in kept:
            continue
        kept[name] = text = without_comments(files[name])
        for other in re.findall(r'#\s*include\s*["<]([^">]+)[">]', text):
            places = [os.path.normpath(f"{d}/{other}") for d in [os.path.dirname(name)] + FOLDERS]
            found = next((p for p in places if p in files), None)
            if found and other not in OURS:
                todo.append(found)

    for f in ("library", "include", "tf-psa-crypto"):
        shutil.rmtree(os.path.join(HERE, f), ignore_errors=True)
    notice = f"/* {version}, changed for Colibri: only without its comments, see update.py.\n   Copyright The Mbed TLS Contributors. SPDX-License-Identifier: Apache-2.0 OR GPL-2.0-or-later */\n"
    for name, text in kept.items():
        path = os.path.join(HERE, *name.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", newline="\n") as f:
            f.write(notice + text)
    with open(os.path.join(HERE, "LICENSE"), "w", newline="\n") as f:
        f.write(files["LICENSE"])
    with open(os.path.join(HERE, "files.rs"), "w", newline="\n") as f: # for src/https.rs
        f.write("// Written by update.py.\n&[\n")
        for name in sorted(kept) + sorted(OURS.values()):
            f.write(f'    ("{name}", include_str!("{name}")),\n')
        f.write("]\n")
    print(f"{version}: {len(sources)} files and {len(kept) - len(sources)} headers, {sum(map(len, kept.values())) // 1024} KB")


main()
