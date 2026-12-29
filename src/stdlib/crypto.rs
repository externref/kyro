use super::native::{Arguments, Data, Object, Param, Result, byte_list};
use crate::interpreter::{interpreter::Interpreter, runtime_error::RuntimeError, value::Value};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use base64::{
    Engine,
    alphabet::{Alphabet, STANDARD, URL_SAFE},
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use ring::{
    digest, hmac,
    rand::{SecureRandom, SystemRandom},
    signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey},
};
use std::io::Read;

const KEY_SIZE: usize = 32;
const NONCE_SIZE: usize = 24;
const MIN_SALT: usize = 8;
const MAX_RANDOM: u32 = 1 << 20;
const MAX_INTEGER: f64 = 9_007_199_254_740_991.0;
const VERSION: u8 = 1;

const ALGORITHM: Param = ("algorithm", Some(|| text("sha256")));
const FORMAT: Param = ("format", Some(|| text("hex")));
const BASE64_FORMAT: Param = ("format", Some(|| text("base64url")));
const CONTEXT: Param = ("context", Some(|| text("")));

pub fn get_module() -> Value {
    let module = Object::new().field("__name__", text("std:crypto"));
    let module = add_hashes(module);
    let module = add_random(module);
    let module = add_passwords(module);
    let module = add_encryption(module);
    let module = add_signatures(module);
    add_encodings(module).build(
        "crypto",
        Some(
            "This module contains hashes, secure random values, password hashing, encryption and signatures.",
        ),
    )
}

fn add_hashes(module: Object) -> Object {
    module
        .method(
            "hash",
            &[("data", None), ALGORITHM, FORMAT],
            (),
            |_, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let algorithm = digest_algorithm(i, &a.string(i)?)?;
                let format = a.string(i)?;
                encode(i, digest::digest(algorithm, &data).as_ref(), &format)
            },
        )
        .method(
            "hash_file",
            &[("path", None), ALGORITHM, FORMAT],
            (),
            |_, i, mut a| {
                let path = a.string(i)?;
                let mut context = digest::Context::new(digest_algorithm(i, &a.string(i)?)?);
                let format = a.string(i)?;
                let read = std::fs::File::open(&path).and_then(|mut file| {
                    let mut buffer = vec![0; 64 * 1024];
                    loop {
                        match file.read(&mut buffer) {
                            Ok(0) => return Ok(()),
                            Ok(count) => context.update(&buffer[..count]),
                            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                            Err(e) => return Err(e),
                        }
                    }
                });
                read.map_err(|e| {
                    let message = format!("Failed to read file '{path}': {e}");
                    i.raise_error("IOError", &message, i.current_token())
                })?;
                encode(i, context.finish().as_ref(), &format)
            },
        )
        .method(
            "hmac",
            &[("data", None), ("key", None), ALGORITHM, FORMAT],
            (),
            |_, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let key = a.data(i)?.into_bytes();
                let algorithm = match a.string(i)?.as_str() {
                    "sha1" => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
                    "sha256" => hmac::HMAC_SHA256,
                    "sha384" => hmac::HMAC_SHA384,
                    "sha512" => hmac::HMAC_SHA512,
                    name => return Err(unknown_algorithm(i, name)),
                };
                let format = a.string(i)?;
                let tag = hmac::sign(&hmac::Key::new(algorithm, &key), &data);
                encode(i, tag.as_ref(), &format)
            },
        )
        .method(
            "equal",
            &[("first", None), ("second", None)],
            (),
            |_, i, mut a| {
                let first = a.data(i)?.into_bytes();
                let second = a.data(i)?.into_bytes();
                // comparing HMACs with a random key takes the same time wherever the values differ
                let key = hmac::Key::new(hmac::HMAC_SHA256, &random::<KEY_SIZE>(i)?);
                let tag = hmac::sign(&key, &first);
                Ok(Value::Bool(
                    hmac::verify(&key, &second, tag.as_ref()).is_ok(),
                ))
            },
        )
}

fn add_random(module: Object) -> Object {
    module
        .method("random_bytes", &[("count", None)], (), |_, i, mut a| {
            let mut bytes = vec![0; a.integer(i, 1, MAX_RANDOM)? as usize];
            fill(i, &mut bytes)?;
            Ok(byte_list(&bytes))
        })
        .method(
            "random_token",
            &[("size", Some(|| Value::Number(32.0)))],
            (),
            |_, i, mut a| {
                let mut bytes = vec![0; a.integer(i, 1, MAX_RANDOM)? as usize];
                fill(i, &mut bytes)?;
                Ok(Value::String(to_base64(&bytes)))
            },
        )
        .method(
            "random_integer",
            &[("min", None), ("max", None)],
            (),
            |_, i, mut a| {
                let min = whole_number(i, &mut a, "min")?;
                let max = whole_number(i, &mut a, "max")?;
                if min > max {
                    return Err(value_error(i, "'min' can't be larger than 'max'."));
                }
                let count = (max - min) as u64 + 1;
                let limit = u64::MAX - u64::MAX % count;
                loop {
                    let value = u64::from_le_bytes(random(i)?);
                    if value < limit {
                        return Ok(Value::Number((min + (value % count) as i64) as f64));
                    }
                }
            },
        )
}

fn add_passwords(module: Object) -> Object {
    module
        .method("hash_password", &[("password", None)], (), |_, i, mut a| {
            let password = a.string(i)?;
            Argon2::default()
                .hash_password(password.as_bytes())
                .map(|hash| Value::String(hash.to_string()))
                .map_err(|e| value_error(i, &format!("Failed to hash the password: {e}.")))
        })
        .method(
            "verify_password",
            &[("password", None), ("hash", None)],
            (),
            |_, i, mut a| {
                let password = a.string(i)?;
                let hash = a.string(i)?;
                let message =
                    "Argument 'hash' to verify_password() must come from hash_password().";
                let hash = PasswordHash::new(&hash).map_err(|_| value_error(i, message))?;
                match Argon2::default().verify_password(password.as_bytes(), &hash) {
                    Ok(()) => Ok(Value::Bool(true)),
                    Err(argon2::password_hash::Error::PasswordInvalid) => Ok(Value::Bool(false)),
                    Err(_) => Err(value_error(i, message)),
                }
            },
        )
        .method(
            "derive_key",
            &[("password", None), ("salt", None)],
            (),
            |_, i, mut a| {
                let password = a.string(i)?;
                let salt = a.data(i)?.into_bytes();
                if salt.len() < MIN_SALT {
                    let message = format!("The salt must have at least {MIN_SALT} bytes.");
                    return Err(value_error(i, &message));
                }
                let mut key = [0; KEY_SIZE];
                Argon2::default()
                    .hash_password_into(password.as_bytes(), &salt, &mut key)
                    .map_err(|e| value_error(i, &format!("Failed to derive a key: {e}.")))?;
                Ok(Value::String(to_base64(&key)))
            },
        )
}

fn add_encryption(module: Object) -> Object {
    module
        .method("generate_key", &[], (), |_, i, _| {
            Ok(Value::String(to_base64(&random::<KEY_SIZE>(i)?)))
        })
        .method(
            "encrypt",
            &[("data", None), ("key", None), CONTEXT],
            (),
            |_, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let cipher = XChaCha20Poly1305::new(&key(i, &mut a, "key")?.into());
                let context = a.data(i)?.into_bytes();
                let nonce = random::<NONCE_SIZE>(i)?;
                let payload = Payload {
                    msg: &data,
                    aad: &context,
                };
                let encrypted = cipher
                    .encrypt(&XNonce::from(nonce), payload)
                    .map_err(|_| value_error(i, "The data is too long to encrypt."))?;
                let message = [&[VERSION], nonce.as_slice(), &encrypted].concat();
                Ok(Value::String(to_base64(&message)))
            },
        )
        .method(
            "decrypt",
            &[("encrypted", None), ("key", None), CONTEXT],
            (),
            |_, i, a| {
                let bytes = decrypt(i, a)?;
                String::from_utf8(bytes).map(Value::String).map_err(|_| {
                    value_error(i, "The data isn't text. Use decrypt_bytes() to read it.")
                })
            },
        )
        .method(
            "decrypt_bytes",
            &[("encrypted", None), ("key", None), CONTEXT],
            (),
            |_, i, a| Ok(byte_list(&decrypt(i, a)?)),
        )
}

fn decrypt(i: &Interpreter, mut a: Arguments) -> Result<Vec<u8>> {
    let encrypted = a.string(i)?;
    let cipher = XChaCha20Poly1305::new(&key(i, &mut a, "key")?.into());
    let context = a.data(i)?.into_bytes();
    let decrypted = from_base64(&encrypted, URL_SAFE).and_then(|message| {
        let (&version, message) = message.split_first()?;
        let (nonce, message) = message.split_first_chunk::<NONCE_SIZE>()?;
        let payload = Payload {
            msg: message,
            aad: &context,
        };
        (version == VERSION).then_some(())?;
        cipher.decrypt(&XNonce::from(*nonce), payload).ok()
    });
    let message = "Failed to decrypt: the key or context is wrong, or the data was changed.";
    decrypted.ok_or_else(|| value_error(i, message))
}

fn add_signatures(module: Object) -> Object {
    module
        .method("generate_key_pair", &[], (), |_, i, _| {
            let private_key = random::<KEY_SIZE>(i)?;
            let pair = signing_pair(i, &private_key)?;
            Ok(Object::new()
                .field("private_key", Value::String(to_base64(&private_key)))
                .field(
                    "public_key",
                    Value::String(to_base64(pair.public_key().as_ref())),
                )
                .dict())
        })
        .method(
            "sign",
            &[("data", None), ("private_key", None)],
            (),
            |_, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let pair = signing_pair(i, &key(i, &mut a, "private_key")?)?;
                Ok(Value::String(to_base64(pair.sign(&data).as_ref())))
            },
        )
        .method(
            "verify",
            &[("data", None), ("signature", None), ("public_key", None)],
            (),
            |_, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let signature = from_base64(&a.string(i)?, URL_SAFE);
                let public_key = UnparsedPublicKey::new(&ED25519, key(i, &mut a, "public_key")?);
                let is_valid = signature.is_some_and(|s| public_key.verify(&data, &s).is_ok());
                Ok(Value::Bool(is_valid))
            },
        )
}

fn add_encodings(module: Object) -> Object {
    module
        .method(
            "encode",
            &[("data", None), BASE64_FORMAT],
            (),
            |_, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let format = a.string(i)?;
                encode(i, &data, &format)
            },
        )
        .method(
            "decode",
            &[("text", None), BASE64_FORMAT],
            (),
            |_, i, mut a| {
                let text = a.string(i)?;
                let format = a.string(i)?;
                let bytes = match format.as_str() {
                    "hex" => from_hex(&text),
                    "base64" => from_base64(&text, STANDARD),
                    "base64url" => from_base64(&text, URL_SAFE),
                    _ => return Err(unknown_format(i, &format, "'hex', 'base64' or 'base64url'")),
                };
                bytes
                    .map(|bytes| byte_list(&bytes))
                    .ok_or_else(|| value_error(i, &format!("The text isn't valid {format}.")))
            },
        )
        .method("to_text", &[("data", None)], (), |_, i, mut a| {
            String::from_utf8(a.data(i)?.into_bytes())
                .map(Value::String)
                .map_err(|_| value_error(i, "The bytes aren't UTF-8 text."))
        })
}

fn text(text: &str) -> Value {
    Value::String(text.to_string())
}

fn value_error(i: &Interpreter, message: &str) -> RuntimeError {
    i.raise_error("ValueError", message, i.current_token())
}

fn unknown_algorithm(i: &Interpreter, name: &str) -> RuntimeError {
    let message =
        format!("Unknown algorithm '{name}'. Use 'sha256', 'sha384', 'sha512' or 'sha1'.");
    value_error(i, &message)
}

fn unknown_format(i: &Interpreter, name: &str, known: &str) -> RuntimeError {
    value_error(i, &format!("Unknown format '{name}'. Use {known}."))
}

fn digest_algorithm(i: &Interpreter, name: &str) -> Result<&'static digest::Algorithm> {
    match name {
        "sha1" => Ok(&digest::SHA1_FOR_LEGACY_USE_ONLY),
        "sha256" => Ok(&digest::SHA256),
        "sha384" => Ok(&digest::SHA384),
        "sha512" => Ok(&digest::SHA512),
        _ => Err(unknown_algorithm(i, name)),
    }
}

fn fill(i: &Interpreter, bytes: &mut [u8]) -> Result<()> {
    SystemRandom::new()
        .fill(bytes)
        .map_err(|_| value_error(i, "The system can't provide random values."))
}

fn random<const N: usize>(i: &Interpreter) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    fill(i, &mut bytes)?;
    Ok(bytes)
}

fn whole_number(i: &Interpreter, a: &mut Arguments, name: &str) -> Result<i64> {
    let (class, expected) = match a.next() {
        Value::Number(n) if n.fract() == 0.0 && n.abs() <= MAX_INTEGER => return Ok(n as i64),
        Value::Number(_) => ("ValueError", "a whole number below 2^53"),
        _ => ("TypeError", "a number"),
    };
    let message = format!("Argument '{name}' to random_integer() must be {expected}.");
    Err(i.raise_error(class, &message, i.current_token()))
}

fn key(i: &Interpreter, a: &mut Arguments, name: &str) -> Result<[u8; KEY_SIZE]> {
    let bytes = match a.data(i)? {
        Data::Text(text) => from_base64(&text, URL_SAFE),
        Data::Bytes(bytes) => Some(bytes),
    };
    bytes
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| {
            let source = match name {
                "key" => "generate_key() or derive_key()",
                _ => "generate_key_pair()",
            };
            let message = format!("Argument '{name}' must be a key from {source}.");
            value_error(i, &message)
        })
}

fn signing_pair(i: &Interpreter, private_key: &[u8]) -> Result<Ed25519KeyPair> {
    Ed25519KeyPair::from_seed_unchecked(private_key)
        .map_err(|_| value_error(i, "The private key isn't valid."))
}

fn encode(i: &Interpreter, bytes: &[u8], format: &str) -> Result<Value> {
    match format {
        "hex" => Ok(Value::String(
            bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
        )),
        "base64" => Ok(Value::String(
            base64::engine::general_purpose::STANDARD.encode(bytes),
        )),
        "base64url" => Ok(Value::String(to_base64(bytes))),
        "bytes" => Ok(byte_list(bytes)),
        _ => {
            let known = "'hex', 'base64', 'base64url' or 'bytes'";
            Err(unknown_format(i, format, known))
        }
    }
}

fn to_base64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn from_base64(text: &str, alphabet: Alphabet) -> Option<Vec<u8>> {
    let padding = DecodePaddingMode::Indifferent;
    let config = GeneralPurposeConfig::new().with_decode_padding_mode(padding);
    GeneralPurpose::new(&alphabet, config).decode(text).ok()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<_>> = text.chars().map(|c| c.to_digit(16)).collect();
    let pairs = digits?;
    let bytes = pairs.chunks(2).map(|pair| match pair {
        [high, low] => Some((high * 16 + low) as u8),
        _ => None,
    });
    bytes.collect()
}
