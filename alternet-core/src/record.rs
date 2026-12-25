//! Signed records: everything AlterNet stores in the DHT.
//!
//! The DHT is untrusted storage. A record's key is derived from its author, so
//! a node can check without further context that a value belongs under the key
//! it is offered for, and only the holder of the author's key can produce or
//! replace it. Among several valid records the highest sequence number wins.

use crate::error::{AlterNetError, Result};
use crate::identity::{self, Author};
use crate::types::Cid;
use crate::util::{decode, encode, now_secs};
use libp2p::identity::Keypair;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Largest encoded record accepted from the network.
pub const MAX_RECORD_SIZE: usize = 32 * 1024;
/// Records dated further in the future than this are refused.
const MAX_CLOCK_SKEW_SECS: u64 = 10 * 60;
const SIGNING_DOMAIN: &str = "alternet record v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecordKind {
    /// [`Manifest`]: the current version of a site.
    Manifest,
    /// [`NameList`]: petnames an author shares.
    Names,
    /// [`TrustList`]: whose petnames an author relies on.
    Trust,
    /// [`Zone`]: a subname handed to another key. The topic is the subname.
    Zone,
    /// [`RelayKey`]: the onion key of a node that relays for others.
    RelayKey,
}

/// DHT key derived from an arbitrary structured label.
pub fn dht_key<T: Serialize>(label: &T) -> [u8; 32] {
    let bytes = encode(label).expect("labels are always encodable");
    blake3::derive_key("alternet dht key v1", &bytes)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRecord {
    pub kind: RecordKind,
    pub author: Author,
    /// Distinguishes several records of one kind and author; usually empty.
    pub topic: String,
    pub sequence: u64,
    pub issued_at: u64,
    #[serde(with = "serde_bytes")]
    pub payload: Vec<u8>,
    #[serde(with = "serde_bytes")]
    pub signature: Vec<u8>,
}

impl SignedRecord {
    pub fn create<T: Serialize>(
        keypair: &Keypair,
        kind: RecordKind,
        topic: &str,
        sequence: u64,
        payload: &T,
    ) -> Result<Self> {
        let mut record = Self {
            kind,
            author: Author::from_keypair(keypair),
            topic: topic.to_string(),
            sequence,
            issued_at: now_secs(),
            payload: encode(payload)?,
            signature: Vec::new(),
        };
        record.signature = identity::sign(keypair, SIGNING_DOMAIN, &record.signed_bytes()?)?;
        if record.to_bytes()?.len() > MAX_RECORD_SIZE {
            return Err(AlterNetError::InvalidInput(format!(
                "record is larger than {} KiB",
                MAX_RECORD_SIZE / 1024
            )));
        }
        Ok(record)
    }

    fn signed_bytes(&self) -> Result<Vec<u8>> {
        encode(&(
            self.kind,
            &self.author,
            &self.topic,
            self.sequence,
            self.issued_at,
            serde_bytes::Bytes::new(&self.payload),
        ))
    }

    pub fn key_for(kind: RecordKind, author: &Author, topic: &str) -> [u8; 32] {
        dht_key(&("record", kind, author, topic))
    }

    pub fn key(&self) -> [u8; 32] {
        Self::key_for(self.kind, &self.author, &self.topic)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        encode(self)
    }

    /// Decodes a record and verifies its size, date, signature and payload.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_RECORD_SIZE {
            return Err(AlterNetError::RecordRejected("too large".into()));
        }
        let record: Self = decode(bytes)?;
        record.verify()?;
        Ok(record)
    }

    pub fn verify(&self) -> Result<()> {
        if self.issued_at > now_secs().saturating_add(MAX_CLOCK_SKEW_SECS) {
            return Err(AlterNetError::RecordRejected("dated in the future".into()));
        }
        identity::verify(
            &self.author,
            SIGNING_DOMAIN,
            &self.signed_bytes()?,
            &self.signature,
        )?;
        let topic_ok = match self.kind {
            RecordKind::Manifest => self.payload::<Manifest>()?.validate().map(|()| true)?,
            RecordKind::Names => self.payload::<NameList>()?.validate(),
            RecordKind::Trust => self.payload::<TrustList>()?.validate(),
            RecordKind::Zone => {
                self.payload::<Zone>()?;
                return if is_valid_name(&self.topic) {
                    Ok(())
                } else {
                    Err(AlterNetError::RecordRejected("invalid subname".into()))
                };
            }
            RecordKind::RelayKey => {
                self.payload::<RelayKey>()?;
                true
            }
        };
        if !topic_ok || !self.topic.is_empty() {
            return Err(AlterNetError::RecordRejected("malformed".into()));
        }
        Ok(())
    }

    /// Verifies a record received for a specific DHT key.
    pub fn open_for_key(key: &[u8], bytes: &[u8]) -> Result<Self> {
        let record = Self::from_bytes(bytes)?;
        if record.key() != key {
            return Err(AlterNetError::RecordRejected(
                "stored under the wrong key".into(),
            ));
        }
        Ok(record)
    }

    pub fn payload<T: DeserializeOwned>(&self) -> Result<T> {
        decode(&self.payload)
    }

    /// Whether this record replaces `other`. Ties are broken by content, so
    /// every node settles on the same record.
    pub fn supersedes(&self, other: &Self) -> bool {
        (self.sequence, &self.payload, &self.signature)
            > (other.sequence, &other.payload, &other.signature)
    }
}

/// Picks the winning record out of several candidates.
pub fn newest(records: impl IntoIterator<Item = SignedRecord>) -> Option<SignedRecord> {
    records
        .into_iter()
        .reduce(|a, b| if b.supersedes(&a) { b } else { a })
}

/// One version of a site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub root: Cid,
    #[serde(default)]
    pub meta: SiteMeta,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteMeta {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Normalised tags under which the site can be found.
    #[serde(default)]
    pub tags: Vec<String>,
    /// AlterChat invite (`alterchat://connect?…`) for contacting the author.
    #[serde(default)]
    pub contact: Option<String>,
    /// Salt of the passphrase; present when file contents are encrypted.
    #[serde(default)]
    pub encryption_salt: Option<[u8; 16]>,
}

pub const MAX_TAGS: usize = 10;
const MAX_TITLE: usize = 200;
const MAX_DESCRIPTION: usize = 2000;
const MAX_CONTACT: usize = 2048;

impl Manifest {
    pub fn validate(&self) -> Result<()> {
        let fail = |what: &str| Err(AlterNetError::InvalidInput(what.to_string()));
        let meta = &self.meta;
        if meta.title.len() > MAX_TITLE {
            return fail("the title is too long");
        }
        if meta.description.len() > MAX_DESCRIPTION {
            return fail("the description is too long");
        }
        if meta.tags.len() > MAX_TAGS {
            return fail("a site can have at most 10 tags");
        }
        if meta
            .tags
            .iter()
            .any(|t| normalize_tag(t).as_deref() != Some(t))
        {
            return fail("tags may only contain letters, digits and `-`");
        }
        if let Some(contact) = &meta.contact
            && !is_valid_contact(contact)
        {
            return fail("the contact must be an alterchat://connect link");
        }
        Ok(())
    }
}

/// Contacts are handed to the operating system, so only this exact link type is accepted.
pub fn is_valid_contact(text: &str) -> bool {
    text.len() <= MAX_CONTACT
        && text.starts_with("alterchat://connect?")
        && text.bytes().all(|b| {
            b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'<' | b'>' | b'`' | b'\\')
        })
}

/// Lowercases a tag and checks it. `None` if it cannot be used.
pub fn normalize_tag(tag: &str) -> Option<String> {
    let tag = tag.trim().trim_start_matches('#').to_lowercase();
    let ok =
        !tag.is_empty() && tag.len() <= 64 && tag.chars().all(|c| c.is_alphanumeric() || c == '-');
    ok.then_some(tag)
}

/// Petnames and subnames: 1–40 characters of `a-z`, `0-9`, `-`, `_`.
pub fn is_valid_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameList(pub Vec<(String, Author)>);

impl NameList {
    fn validate(&self) -> bool {
        self.0.len() <= 512 && self.0.iter().all(|(name, _)| is_valid_name(name))
    }

    pub fn get(&self, name: &str) -> Option<Author> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, a)| *a)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustList(pub Vec<Author>);

impl TrustList {
    fn validate(&self) -> bool {
        self.0.len() <= 512
    }
}

/// `None` withdraws an earlier delegation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    pub target: Option<Author>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayKey {
    pub x25519: [u8; 32],
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn manifest(root: &[u8]) -> Manifest {
        Manifest {
            root: Cid::of(root),
            meta: SiteMeta::default(),
        }
    }

    #[test]
    fn round_trip_and_key_binding() {
        let kp = Keypair::generate_ed25519();
        let r = SignedRecord::create(&kp, RecordKind::Manifest, "", 3, &manifest(b"a")).unwrap();
        let bytes = r.to_bytes().unwrap();
        assert_eq!(SignedRecord::open_for_key(&r.key(), &bytes).unwrap(), r);
        let other = Author::from_keypair(&Keypair::generate_ed25519());
        let foreign_key = SignedRecord::key_for(RecordKind::Manifest, &other, "");
        assert!(SignedRecord::open_for_key(&foreign_key, &bytes).is_err());
    }

    #[test]
    fn every_field_is_signed() {
        let kp = Keypair::generate_ed25519();
        let r = SignedRecord::create(&kp, RecordKind::Manifest, "", 3, &manifest(b"a")).unwrap();
        let mut sequence = r.clone();
        sequence.sequence = 9;
        let mut payload = r.clone();
        payload.payload = encode(&manifest(b"b")).unwrap();
        let mut date = r.clone();
        date.issued_at -= 1;
        let mut author = r.clone();
        author.author = Author::from_keypair(&Keypair::generate_ed25519());
        for bad in [sequence, payload, date, author] {
            assert!(SignedRecord::from_bytes(&bad.to_bytes().unwrap()).is_err());
        }
    }

    #[test]
    fn newest_wins_regardless_of_order() {
        let kp = Keypair::generate_ed25519();
        let make = |seq, root: &[u8]| {
            SignedRecord::create(&kp, RecordKind::Manifest, "", seq, &manifest(root)).unwrap()
        };
        let (a, b, c) = (make(1, b"1"), make(2, b"2"), make(2, b"3"));
        let forward = newest([a.clone(), b.clone(), c.clone()]).unwrap();
        let backward = newest([c, b, a]).unwrap();
        assert_eq!(forward, backward);
        assert_eq!(forward.sequence, 2);
    }

    #[test]
    fn metadata_is_validated() {
        let kp = Keypair::generate_ed25519();
        let with = |meta| {
            let m = Manifest {
                root: Cid::of(b""),
                meta,
            };
            let r = SignedRecord::create(&kp, RecordKind::Manifest, "", 1, &m).unwrap();
            r.verify()
        };
        assert!(
            with(SiteMeta {
                tags: vec!["blog".into(), "türkçe".into()],
                ..Default::default()
            })
            .is_ok()
        );
        assert!(
            with(SiteMeta {
                tags: vec!["Not Normal".into()],
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            with(SiteMeta {
                title: "x".repeat(300),
                ..Default::default()
            })
            .is_err()
        );
        for (contact, ok) in [
            ("alterchat://connect?peer=abc", true),
            ("https://example.com", false),
            ("alterchat://connect?x=\" onclick=", false),
            ("file:///etc/passwd", false),
        ] {
            let meta = SiteMeta {
                contact: Some(contact.into()),
                ..Default::default()
            };
            assert_eq!(with(meta).is_ok(), ok, "{contact}");
        }
    }

    #[test]
    fn names_and_tags() {
        assert_eq!(normalize_tag(" #Blog "), Some("blog".into()));
        assert_eq!(normalize_tag("a b"), None);
        assert!(is_valid_name("alice_2"));
        for bad in ["", "Alice", "a.b", "a/b", &"x".repeat(41)] {
            assert!(!is_valid_name(bad), "{bad}");
        }
    }
}
