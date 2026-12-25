//! Identity keys and `alter://` addresses.
//!
//! An address is the publisher's Ed25519 public key: `base32(version || key ||
//! checksum)`, 56 lowercase characters. Whoever holds the key controls the
//! address, and nobody else can publish under it. The checksum only catches typing
//! mistakes.

use crate::error::{AlterNetError, Result};
use crate::util::{os_random, write_atomic};
use crate::{crypto, util};
use libp2p::PeerId;
use libp2p::identity::{Keypair, PublicKey, ed25519};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::str::FromStr;
use zeroize::Zeroizing;

pub const SCHEME: &str = "alter://";
const ADDRESS_VERSION: u8 = 1;
const ADDRESS_CHARS: usize = 56;

/// Public key of a publisher, which is also the site address.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Author(pub [u8; 32]);

impl Author {
    pub fn from_keypair(keypair: &Keypair) -> Self {
        Self::from_public_key(&keypair.public()).expect("identities are always Ed25519")
    }

    pub fn from_public_key(key: &PublicKey) -> Option<Self> {
        Some(Self(key.clone().try_into_ed25519().ok()?.to_bytes()))
    }

    /// Ed25519 peer ids embed the public key, so a peer id can be turned back
    /// into the address of the person running that node.
    pub fn from_peer_id(peer: &PeerId) -> Option<Self> {
        let multihash = peer.as_ref();
        if multihash.code() != 0 {
            return None;
        }
        Self::from_public_key(&PublicKey::try_decode_protobuf(multihash.digest()).ok()?)
    }

    pub fn public_key(&self) -> Result<PublicKey> {
        ed25519::PublicKey::try_from_bytes(&self.0)
            .map(Into::into)
            .map_err(|_| AlterNetError::Crypto("not a valid Ed25519 public key".into()))
    }

    pub fn peer_id(&self) -> Result<PeerId> {
        Ok(self.public_key()?.to_peer_id())
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> Result<()> {
        if self.public_key()?.verify(message, signature) {
            Ok(())
        } else {
            Err(AlterNetError::SignatureInvalid)
        }
    }

    fn checksum(key: &[u8; 32]) -> [u8; 2] {
        let mut hasher = blake3::Hasher::new_derive_key("alternet address checksum v1");
        hasher.update(&[ADDRESS_VERSION]).update(key);
        let hash = hasher.finalize();
        [hash.as_bytes()[0], hash.as_bytes()[1]]
    }

    /// The part after `alter://`.
    pub fn host(&self) -> String {
        let mut raw = [0u8; 35];
        raw[0] = ADDRESS_VERSION;
        raw[1..33].copy_from_slice(&self.0);
        raw[33..].copy_from_slice(&Self::checksum(&self.0));
        data_encoding::BASE32_NOPAD
            .encode(&raw)
            .to_ascii_lowercase()
    }

    pub fn uri(&self) -> String {
        format!("{SCHEME}{}", self.host())
    }

    /// True when `text` has the shape of an address (as opposed to a petname).
    pub fn looks_like_host(text: &str) -> bool {
        text.len() == ADDRESS_CHARS
            && text
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || (b'2'..=b'7').contains(&b))
    }
}

impl FromStr for Author {
    type Err = AlterNetError;

    /// Accepts `alter://<host>[/...]` or a bare host.
    fn from_str(text: &str) -> Result<Self> {
        let invalid = || AlterNetError::InvalidAddress(text.chars().take(120).collect());
        let host = text.strip_prefix(SCHEME).unwrap_or(text);
        let host = host.split('/').next().unwrap_or(host);
        if !Self::looks_like_host(host) {
            return Err(invalid());
        }
        let raw = data_encoding::BASE32_NOPAD
            .decode(host.to_ascii_uppercase().as_bytes())
            .map_err(|_| invalid())?;
        let raw: [u8; 35] = raw.try_into().map_err(|_| invalid())?;
        let mut key = [0u8; 32];
        key.copy_from_slice(&raw[1..33]);
        if raw[0] != ADDRESS_VERSION || raw[33..] != Self::checksum(&key) {
            return Err(invalid());
        }
        let author = Self(key);
        author.public_key().map_err(|_| invalid())?;
        Ok(author)
    }
}

impl std::fmt::Display for Author {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.uri())
    }
}

impl std::fmt::Debug for Author {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Author({}…)", &self.host()[..12])
    }
}

impl Serialize for Author {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        serde_bytes::Bytes::new(&self.0).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Author {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        serde_bytes::ByteArray::<32>::deserialize(d).map(|b| Self(b.into_array()))
    }
}

/// Signs `message` under a domain string, so a signature made for one purpose
/// can never be replayed as another kind of message.
pub fn sign(keypair: &Keypair, domain: &str, message: &[u8]) -> Result<Vec<u8>> {
    keypair
        .sign(&domain_separated(domain, message))
        .map_err(|e| AlterNetError::Crypto(e.to_string()))
}

pub fn verify(author: &Author, domain: &str, message: &[u8], signature: &[u8]) -> Result<()> {
    author.verify(&domain_separated(domain, message), signature)
}

fn domain_separated(domain: &str, message: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(domain.len() + 1 + message.len());
    out.extend_from_slice(domain.as_bytes());
    out.push(0);
    out.extend_from_slice(message);
    out
}

/// Long-term X25519 secret used for onion relaying, derived from the identity.
pub fn relay_secret(keypair: &Keypair) -> Result<crypto::SecretKey> {
    let key = keypair
        .clone()
        .try_into_ed25519()
        .map_err(|e| AlterNetError::Crypto(e.to_string()))?;
    let secret = key.secret();
    Ok(Zeroizing::new(blake3::derive_key(
        "alternet onion relay x25519 v1",
        secret.as_ref(),
    )))
}

const PLAIN_MAGIC: &[u8; 8] = b"ALTNKEY0";
const SEALED_MAGIC: &[u8; 8] = b"ALTNKEY1";

/// Whether the key file at `path` needs a password.
pub fn is_encrypted(path: &Path) -> Result<bool> {
    Ok(std::fs::read(path)?.starts_with(SEALED_MAGIC))
}

/// Loads the identity stored at `path`.
pub fn load(path: &Path, password: Option<&str>) -> Result<Keypair> {
    let bytes = Zeroizing::new(std::fs::read(path)?);
    let encoded = if let Some(rest) = bytes.strip_prefix(SEALED_MAGIC) {
        let password = password.ok_or_else(|| {
            AlterNetError::InvalidInput("the identity is protected; a password is required".into())
        })?;
        let (salt, sealed) = rest
            .split_first_chunk::<16>()
            .ok_or_else(|| AlterNetError::Decode("identity file is truncated".into()))?;
        let key = crypto::derive_password_key(password, salt)?;
        Zeroizing::new(
            crypto::open(&key, sealed)
                .map_err(|_| AlterNetError::InvalidInput("wrong password".into()))?,
        )
    } else if let Some(rest) = bytes.strip_prefix(PLAIN_MAGIC) {
        Zeroizing::new(rest.to_vec())
    } else {
        return Err(AlterNetError::Decode(
            "not an AlterNet identity file".into(),
        ));
    };
    let keypair = Keypair::from_protobuf_encoding(&encoded)
        .map_err(|e| AlterNetError::Decode(e.to_string()))?;
    if Author::from_public_key(&keypair.public()).is_none() {
        return Err(AlterNetError::Decode(
            "identity is not an Ed25519 key".into(),
        ));
    }
    Ok(keypair)
}

/// Stores the identity, encrypted when a password is given.
pub fn save(path: &Path, keypair: &Keypair, password: Option<&str>) -> Result<()> {
    let encoded = Zeroizing::new(
        keypair
            .to_protobuf_encoding()
            .map_err(|e| AlterNetError::Encode(e.to_string()))?,
    );
    let mut out = Zeroizing::new(Vec::new());
    match password.filter(|p| !p.is_empty()) {
        Some(password) => {
            let salt = os_random::<16>();
            let key = crypto::derive_password_key(password, &salt)?;
            out.extend_from_slice(SEALED_MAGIC);
            out.extend_from_slice(&salt);
            out.extend_from_slice(&crypto::seal(&key, &encoded)?);
        }
        None => {
            out.extend_from_slice(PLAIN_MAGIC);
            out.extend_from_slice(&encoded);
        }
    }
    if let Some(parent) = path.parent() {
        util::create_private_dir(parent)?;
    }
    write_atomic(path, &out)
}

/// Loads the identity, creating it on first use. An existing file that cannot
/// be opened is an error and is never overwritten.
pub fn load_or_create(path: &Path, password: Option<&str>) -> Result<Keypair> {
    if path.exists() {
        return load(path, password);
    }
    let keypair = Keypair::generate_ed25519();
    save(path, &keypair, password)?;
    Ok(keypair)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same vector is checked by AlterChat, which shows these addresses.
    #[test]
    fn known_address() {
        let address = "alter://ahlvvgabqkyqvn6vjp7nhslea45a5yls6pnkmizfv4bbu2hxa5irvzej";
        let key: Author = address.parse().unwrap();
        assert_eq!(key.0[..4], [0xd7, 0x5a, 0x98, 0x01]);
        assert_eq!(key.uri().trim_end_matches('/'), address);
    }

    #[test]
    fn address_round_trip() {
        let author = Author::from_keypair(&Keypair::generate_ed25519());
        let uri = author.uri();
        assert_eq!(uri.len(), SCHEME.len() + ADDRESS_CHARS);
        assert_eq!(uri.parse::<Author>().unwrap(), author);
        assert_eq!(
            format!("{uri}/blog/post").parse::<Author>().unwrap(),
            author
        );
        assert_eq!(
            author.host().to_uppercase().parse::<Author>().unwrap(),
            author
        );
        assert_eq!(
            Author::from_peer_id(&author.peer_id().unwrap()),
            Some(author)
        );
    }

    #[test]
    fn typos_and_foreign_schemes_are_rejected() {
        let host = Author::from_keypair(&Keypair::generate_ed25519()).host();
        let mut typo = host.clone().into_bytes();
        typo[20] = if typo[20] == b'a' { b'b' } else { b'a' };
        assert!(String::from_utf8(typo).unwrap().parse::<Author>().is_err());
        assert!(format!("http://{host}").parse::<Author>().is_err());
        assert!("alter://alice".parse::<Author>().is_err());
        assert!("".parse::<Author>().is_err());
    }

    #[test]
    fn signatures_are_bound_to_their_domain() {
        let keypair = Keypair::generate_ed25519();
        let author = Author::from_keypair(&keypair);
        let signature = sign(&keypair, "a", b"msg").unwrap();
        assert!(verify(&author, "a", b"msg", &signature).is_ok());
        assert!(verify(&author, "b", b"msg", &signature).is_err());
        assert!(verify(&author, "a", b"other", &signature).is_err());
    }

    #[test]
    fn identity_file_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("identity.key");
        let created = load_or_create(&path, None).unwrap();
        assert!(!is_encrypted(&path).unwrap());
        assert_eq!(load(&path, None).unwrap().public(), created.public());
    }

    #[test]
    fn wrong_password_never_replaces_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("identity.key");
        let created = load_or_create(&path, Some("right")).unwrap();
        assert!(is_encrypted(&path).unwrap());
        assert!(load_or_create(&path, Some("wrong")).is_err());
        assert!(load_or_create(&path, None).is_err());
        assert_eq!(
            load_or_create(&path, Some("right")).unwrap().public(),
            created.public()
        );
    }
}
