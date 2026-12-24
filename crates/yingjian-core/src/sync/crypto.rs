use crate::{Error, Result};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::Hmac;
use pbkdf2::pbkdf2;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

pub const ITERATIONS: u32 = 210_000;

#[derive(Serialize, Deserialize)]
struct Envelope {
    v: u32,
    iter: u32,
    salt: String,
    iv: String,
    data: String,
}

fn cipher(passphrase: &str, salt: &[u8], iterations: u32) -> Aes256Gcm {
    let mut key = [0u8; 32];
    pbkdf2::<Hmac<Sha256>>(passphrase.as_bytes(), salt, iterations, &mut key)
        .expect("HMAC accepts any key length");
    Aes256Gcm::new((&key).into())
}

pub fn encrypt_text(plaintext: &str, passphrase: &str) -> Result<String> {
    let mut salt = [0; 16];
    let mut iv = [0; 12];
    getrandom::fill(&mut salt).map_err(|_| Error::EncryptFailed)?;
    getrandom::fill(&mut iv).map_err(|_| Error::EncryptFailed)?;
    let data = cipher(passphrase, &salt, ITERATIONS)
        .encrypt(Nonce::from_slice(&iv), plaintext.as_bytes())
        .map_err(|_| Error::EncryptFailed)?;
    Ok(serde_json::to_string(&Envelope {
        v: 1,
        iter: ITERATIONS,
        salt: STANDARD.encode(salt),
        iv: STANDARD.encode(iv),
        data: STANDARD.encode(data),
    })?)
}

pub fn decrypt_text(envelope: &str, passphrase: &str) -> Result<String> {
    let e: Envelope = serde_json::from_str(envelope).map_err(|_| Error::DecryptFailed)?;
    let decode = |s| STANDARD.decode(s).map_err(|_| Error::DecryptFailed);
    let salt = decode(e.salt)?;
    let iv = decode(e.iv)?;
    let data = decode(e.data)?;
    if e.v != 1 || salt.len() != 16 || iv.len() != 12 || data.len() < 16 {
        return Err(Error::DecryptFailed);
    }
    let rounds = if e.iter == 0 { ITERATIONS } else { e.iter };
    let bytes = cipher(passphrase, &salt, rounds)
        .decrypt(Nonce::from_slice(&iv), data.as_slice())
        .map_err(|_| Error::DecryptFailed)?;
    String::from_utf8(bytes).map_err(|_| Error::DecryptFailed)
}
