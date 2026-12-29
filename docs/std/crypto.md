---
title: crypto
---

This module contains hashes, secure random values, password hashing, encryption and signatures.

**Include using**

```kyro
var crypto = use("std:crypto");
```

| To | Use |
| :--- | :--- |
| Store the passwords of users | [`hash_password()`](#hash_password) and [`verify_password()`](#verify_password) |
| Keep data secret | [`encrypt()`](#encrypt) and [`decrypt()`](#decrypt) |
| Create session tokens, reset codes and IDs | [`random_token()`](#random_token) |
| Check that data came from someone who has the same key | [`hmac()`](#hmac) and [`equal()`](#equal) |
| Let anyone check that data came from you | [`sign()`](#sign) and [`verify()`](#verify) |
| Compare files, or notice changes | [`hash()`](#hash) and [`hash_file()`](#hash_file) |

Data is a string, which is used as UTF-8, or a list of bytes from 0 to 255. Keys, tokens, signatures and encrypted data are strings in URL-safe Base64, so they can be stored in files, headers and URLs.

!!! warning "Keep keys secret"
    Don't write keys in your code. Read them from an environment variable with [`std:os`](./os.md), or from a file that isn't shared.

---

## Passwords

### hash_password

```kyro
hash_password(password)
```

Hashes a password with Argon2id, so that it can be stored. The result contains a random salt, so the same password gives a different hash each time. This is slow on purpose, and other tasks wait until it is done.

* **Parameters:**
    * `password` *(String)*: The password.
* **Returns:** *(String)* The hash, with the salt and settings needed to check it.

```kyro
var stored = crypto.hash_password("correct horse");
echo crypto.verify_password("correct horse", stored); // true
echo crypto.verify_password("wrong", stored);         // false
```

### verify_password

```kyro
verify_password(password, hash)
```

Checks if a password belongs to a hash. Throws `ValueError` if the hash isn't valid.

* **Parameters:**
    * `password` *(String)*: The password to check.
    * `hash` *(String)*: The result of `hash_password()`.
* **Returns:** *(Bool)* `true` if the password is correct.

### derive_key

```kyro
derive_key(password, salt)
```

Turns a password into a key for `encrypt()`, with Argon2id. The same password and salt always give the same key.

* **Parameters:**
    * `password` *(String)*: The password.
    * `salt` *(String | List)*: At least 8 bytes, such as a `random_token(16)`. Use a new one for each password and store it with the encrypted data. It isn't secret.
* **Returns:** *(String)* The key.

```kyro
var salt = crypto.random_token(16);
var key = crypto.derive_key("correct horse", salt);
var secret = crypto.encrypt("my diary", key);
```

---

## Encryption

### generate_key

```kyro
generate_key()
```

Creates a random key for `encrypt()`. Whoever has it can read the data, and without it the data is lost.

### encrypt

```kyro
encrypt(data, key, context = "")
```

Encrypts data with XChaCha20-Poly1305. The result also shows if someone changed it, and differs each time.

* **Parameters:**
    * `data` *(String | List)*: The data to keep secret. Its length can still be seen.
    * `key` *(String | List)*: A key from `generate_key()` or `derive_key()`, or a list of 32 bytes.
    * `context` *(String | List, optional)*: What the data belongs to, such as the ID of a user. It isn't secret or part of the result, but `decrypt()` needs the same value.
* **Returns:** *(String)* The encrypted data.

```kyro
var key = crypto.generate_key();
var secret = crypto.encrypt("meet at noon", key);
echo crypto.decrypt(secret, key); // meet at noon
```

### decrypt

```kyro
decrypt(encrypted, key, context = "")
```

Decrypts text from `encrypt()`. Throws `ValueError` if the key or context is wrong, or if the data was changed.

* **Parameters:**
    * `encrypted` *(String)*: The result of `encrypt()`.
    * `key` *(String | List)*: The key that was used to encrypt it.
    * `context` *(String | List, optional)*: The context that was used to encrypt it.
* **Returns:** *(String)* The text.

### decrypt_bytes

```kyro
decrypt_bytes(encrypted, key, context = "")
```

Works like `decrypt()`, but returns a list of bytes. Use it for data that isn't text.

---

## Random Values

These values can't be predicted, so they are safe to use for secrets.

### random_token

```kyro
random_token(size = 32)
```

Creates a random string for session tokens, reset links and similar secrets. It contains letters, digits, `-` and `_`.

* **Parameters:**
    * `size` *(Number, optional)*: The number of random bytes. The string is about a third longer. Use at least 16 for secrets.
* **Returns:** *(String)* The token.

### random_bytes

```kyro
random_bytes(count)
```

Creates a list of random bytes, up to 1048576.

### random_integer

```kyro
random_integer(min, max)
```

Picks a random whole number from `min` to `max`, including both. Each number is equally likely.

```kyro
var dice = crypto.random_integer(1, 6);
```

---

## Hashes

The algorithm is `"sha256"`, `"sha384"`, `"sha512"` or `"sha1"`. SHA-1 isn't secure, so only use it for old systems that need it. The format of the result is `"hex"`, `"base64"`, `"base64url"` or `"bytes"` for a list.

### hash

```kyro
hash(data, algorithm = "sha256", format = "hex")
```

Calculates the hash of data. Don't use it for passwords, as it is too fast: use `hash_password()`.

* **Parameters:**
    * `data` *(String | List)*: The data.
    * `algorithm` *(String, optional)*: `"sha256"`, `"sha384"`, `"sha512"` or `"sha1"`.
    * `format` *(String, optional)*: `"hex"`, `"base64"`, `"base64url"` or `"bytes"`.
* **Returns:** *(String | List)* The hash.

```kyro
echo crypto.hash("abc"); // ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
```

### hash_file

```kyro
hash_file(path, algorithm = "sha256", format = "hex")
```

Calculates the hash of a file, without loading it into memory at once. Throws `IOError` if the file can't be read.

* **Parameters:**
    * `path` *(String)*: The path of the file.
    * `algorithm` *(String, optional)*: `"sha256"`, `"sha384"`, `"sha512"` or `"sha1"`.
    * `format` *(String, optional)*: `"hex"`, `"base64"`, `"base64url"` or `"bytes"`.
* **Returns:** *(String | List)* The hash.

### hmac

```kyro
hmac(data, key, algorithm = "sha256", format = "hex")
```

Calculates a hash that only someone with the key can create. Many services sign their webhooks this way.

* **Parameters:**
    * `data` *(String | List)*: The data.
    * `key` *(String | List)*: The secret key. A string is used as it is, not decoded.
    * `algorithm` *(String, optional)*: `"sha256"`, `"sha384"`, `"sha512"` or `"sha1"`.
    * `format` *(String, optional)*: `"hex"`, `"base64"`, `"base64url"` or `"bytes"`.
* **Returns:** *(String | List)* The hash. Compare it with `equal()`.

```kyro
var body = "{\"paid\": true}";
var received = crypto.hmac(body, "webhook secret");
echo crypto.equal(received, crypto.hmac(body, "webhook secret")); // true
```

### equal

```kyro
equal(first, second)
```

Checks if two secrets are the same. Unlike `==`, the time it takes doesn't show where they differ, which would help someone guess a secret.

---

## Signatures

The owner of a private key signs data, and anyone with the public key can check it. The signatures use Ed25519.

### generate_key_pair

```kyro
generate_key_pair()
```

Creates keys for signatures, as a dictionary with `private_key` and `public_key`. Only the public key can be shared.

### sign

```kyro
sign(data, private_key)
```

Signs data. The data itself isn't encrypted.

* **Parameters:**
    * `data` *(String | List)*: The data.
    * `private_key` *(String | List)*: The private key from `generate_key_pair()`, or a list of 32 bytes.
* **Returns:** *(String)* The signature.

```kyro
var keys = crypto.generate_key_pair();
var signature = crypto.sign("version 2.0", keys["private_key"]);
echo crypto.verify("version 2.0", signature, keys["public_key"]); // true
echo crypto.verify("version 6.6", signature, keys["public_key"]); // false
```

### verify

```kyro
verify(data, signature, public_key)
```

Checks if data was signed with the private key that belongs to a public key.

* **Parameters:**
    * `data` *(String | List)*: The data.
    * `signature` *(String)*: The result of `sign()`.
    * `public_key` *(String | List)*: The public key from `generate_key_pair()`, or a list of 32 bytes.
* **Returns:** *(Bool)* `true` if the signature is valid.

---

## Encodings

These don't protect data, as anyone can decode it.

### encode

```kyro
encode(data, format = "base64url")
```

Converts data to `"base64"`, `"base64url"` or `"hex"` text, or to a list with `"bytes"`.

```kyro
echo crypto.encode("hi", "hex"); // 6869
```

### decode

```kyro
decode(text, format = "base64url")
```

Converts `"base64"`, `"base64url"` or `"hex"` text to a list of bytes. Throws `ValueError` if the text isn't valid.

```kyro
echo crypto.to_text(crypto.decode("aGk=", "base64")); // hi
```

### to_text

```kyro
to_text(data)
```

Converts a list of bytes to a string. Throws `ValueError` if the bytes aren't UTF-8 text.
