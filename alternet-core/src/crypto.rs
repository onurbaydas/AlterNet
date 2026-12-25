//! Symmetric and public-key encryption built from X25519, HKDF, Argon2id and
//! AES-256-GCM.

use crate::error::{AlterNetError, Result};
use crate::util::os_random;
use aes_gcm::{
    Aes256Gcm, Key,
    aead::{Aead, KeyInit},
};
use argon2::Argon2;
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{PublicKey as X25519Public, StaticSecret};
use zeroize::Zeroizing;

const NONCE_LEN: usize = 12;

/// AES-256-GCM key material that is wiped from memory when dropped.
pub type SecretKey = Zeroizing<[u8; 32]>;

fn cipher(key: &[u8; 32]) -> Aes256Gcm {
    let key: &Key<Aes256Gcm> = key.into();
    Aes256Gcm::new(key)
}

/// Encrypts with a fresh random nonce. Output: `nonce || ciphertext || tag`.
pub fn seal(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    let nonce = os_random::<NONCE_LEN>();
    let ciphertext = cipher(key)
        .encrypt((&nonce).into(), plaintext)
        .map_err(|_| AlterNetError::Crypto("encryption failed".into()))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Reverses [`seal`]. Fails if the key is wrong or the data was modified.
pub fn open(key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>> {
    let (nonce, ciphertext) = sealed
        .split_first_chunk::<NONCE_LEN>()
        .ok_or_else(|| AlterNetError::Crypto("ciphertext is too short".into()))?;
    cipher(key)
        .decrypt(nonce.into(), ciphertext)
        .map_err(|_| AlterNetError::Crypto("decryption failed (wrong key or damaged data)".into()))
}

/// Derives a key from a password with Argon2id (64 MiB, 3 passes).
pub fn derive_password_key(password: &str, salt: &[u8; 16]) -> Result<SecretKey> {
    let params = argon2::Params::new(64 * 1024, 3, 1, Some(32))
        .map_err(|e| AlterNetError::Crypto(e.to_string()))?;
    let argon = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| AlterNetError::Crypto(e.to_string()))?;
    Ok(key)
}

/// Message encrypted to the holder of an X25519 secret key.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SealedBox {
    pub ephemeral: [u8; 32],
    #[serde(with = "serde_bytes")]
    pub ciphertext: Vec<u8>,
}

pub fn x25519_public(secret: &[u8; 32]) -> [u8; 32] {
    X25519Public::from(&StaticSecret::from(*secret)).to_bytes()
}

/// Both public keys are bound into the derived key, so a box cannot be
/// re-targeted to another recipient.
fn box_key(shared: &[u8; 32], ephemeral: &[u8; 32], recipient: &[u8; 32]) -> SecretKey {
    let mut info = Vec::with_capacity(96);
    info.extend_from_slice(b"alternet sealed box v1");
    info.extend_from_slice(ephemeral);
    info.extend_from_slice(recipient);
    let mut key = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(None, shared)
        .expand(&info, key.as_mut())
        .expect("32 bytes is a valid HKDF output length");
    key
}

pub fn seal_to(recipient: &[u8; 32], plaintext: &[u8]) -> Result<SealedBox> {
    let secret = StaticSecret::from(os_random::<32>());
    let ephemeral = X25519Public::from(&secret).to_bytes();
    let shared = secret.diffie_hellman(&X25519Public::from(*recipient));
    if !shared.was_contributory() {
        return Err(AlterNetError::Crypto("recipient key is not usable".into()));
    }
    let key = box_key(shared.as_bytes(), &ephemeral, recipient);
    Ok(SealedBox {
        ephemeral,
        ciphertext: seal(&key, plaintext)?,
    })
}

pub fn open_box(secret: &[u8; 32], sealed: &SealedBox) -> Result<Vec<u8>> {
    let shared = StaticSecret::from(*secret).diffie_hellman(&X25519Public::from(sealed.ephemeral));
    if !shared.was_contributory() {
        return Err(AlterNetError::Crypto("sender key is not usable".into()));
    }
    let key = box_key(shared.as_bytes(), &sealed.ephemeral, &x25519_public(secret));
    open(&key, &sealed.ciphertext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_round_trip_and_tamper_detection() {
        let key = os_random::<32>();
        let mut sealed = seal(&key, b"hello").unwrap();
        assert_eq!(open(&key, &sealed).unwrap(), b"hello");
        assert_ne!(sealed, seal(&key, b"hello").unwrap(), "nonces must differ");
        *sealed.last_mut().unwrap() ^= 1;
        assert!(open(&key, &sealed).is_err());
        assert!(open(&key, b"short").is_err());
    }

    #[test]
    fn sealed_box_only_opens_for_recipient() {
        let alice = os_random::<32>();
        let bob = os_random::<32>();
        let sealed = seal_to(&x25519_public(&alice), b"for alice").unwrap();
        assert_eq!(open_box(&alice, &sealed).unwrap(), b"for alice");
        assert!(open_box(&bob, &sealed).is_err());
    }

    #[test]
    fn low_order_public_key_is_refused() {
        assert!(seal_to(&[0u8; 32], b"x").is_err());
    }

    #[test]
    fn password_key_depends_on_password_and_salt() {
        let a = derive_password_key("one", &[1; 16]).unwrap();
        assert_eq!(*a, *derive_password_key("one", &[1; 16]).unwrap());
        assert_ne!(*a, *derive_password_key("two", &[1; 16]).unwrap());
        assert_ne!(*a, *derive_password_key("one", &[2; 16]).unwrap());
    }
}
