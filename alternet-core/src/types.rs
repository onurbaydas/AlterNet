//! Content identifiers, the content graph and protocol limits.

use crate::error::{AlterNetError, Result};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Files are split into chunks of this size.
pub const CHUNK_SIZE: usize = 256 * 1024;
/// Largest block accepted from disk or from a peer.
pub const MAX_BLOCK_SIZE: usize = 1024 * 1024;
/// Most links a file node may hold; larger files use several levels.
pub const MAX_LINKS: usize = 4096;
/// Most entries a single directory may hold.
pub const MAX_DIR_ENTRIES: usize = 8192;
/// Deepest directory or link nesting followed while reading.
pub const MAX_DEPTH: usize = 64;
/// Most blocks a site may consist of (about 256 GiB of file data).
pub const MAX_SITE_BLOCKS: usize = 1_000_000;

/// Content identifier: the BLAKE3 hash of a block.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cid(pub [u8; 32]);

impl Cid {
    pub fn of(data: &[u8]) -> Self {
        Self(*blake3::hash(data).as_bytes())
    }

    /// Fails unless `data` is exactly the content this identifier names.
    pub fn check(&self, data: &[u8]) -> Result<()> {
        let computed = Self::of(data);
        if computed == *self {
            Ok(())
        } else {
            Err(AlterNetError::HashMismatch {
                expected: self.to_string(),
                computed: computed.to_string(),
            })
        }
    }
}

impl std::fmt::Display for Cid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&data_encoding::HEXLOWER.encode(&self.0))
    }
}

impl std::fmt::Debug for Cid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cid({}…)", &self.to_string()[..12])
    }
}

impl FromStr for Cid {
    type Err = AlterNetError;

    fn from_str(text: &str) -> Result<Self> {
        data_encoding::HEXLOWER
            .decode(text.as_bytes())
            .ok()
            .and_then(|b| b.try_into().ok())
            .map(Self)
            .ok_or_else(|| AlterNetError::InvalidInput("not a content id".into()))
    }
}

impl Serialize for Cid {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        serde_bytes::Bytes::new(&self.0).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Cid {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        serde_bytes::ByteArray::<32>::deserialize(d).map(|b| Self(b.into_array()))
    }
}

/// A block, decoded. Blocks form a tree whose root is named by the manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Node {
    /// File data (encrypted when the site is encrypted).
    Leaf(#[serde(with = "serde_bytes")] Vec<u8>),
    /// A file too large for one block: its parts, in order.
    File {
        links: Vec<Cid>,
        size: u64,
    },
    Directory(Vec<DirEntry>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirEntry {
    pub name: String,
    pub cid: Cid,
    /// Total size of the plain file data below this entry.
    pub size: u64,
    pub is_dir: bool,
}

impl Node {
    /// Decodes a block and checks the limits that hold for its kind.
    pub fn decode(block: &[u8]) -> Result<Self> {
        if block.len() > MAX_BLOCK_SIZE {
            return Err(AlterNetError::DagCorrupted("block is too large".into()));
        }
        let node: Self = crate::util::decode(block)?;
        match &node {
            Self::Leaf(_) => {}
            Self::File { links, .. } => {
                if links.is_empty() || links.len() > MAX_LINKS {
                    return Err(AlterNetError::DagCorrupted(
                        "invalid number of parts".into(),
                    ));
                }
            }
            Self::Directory(entries) => {
                if entries.len() > MAX_DIR_ENTRIES {
                    return Err(AlterNetError::DagCorrupted("directory is too large".into()));
                }
                if !entries.iter().all(|e| is_safe_name(&e.name)) {
                    return Err(AlterNetError::DagCorrupted("unsafe file name".into()));
                }
                // Strict ordering also rules out duplicates.
                if !entries.windows(2).all(|w| w[0].name < w[1].name) {
                    return Err(AlterNetError::DagCorrupted(
                        "directory is not sorted".into(),
                    ));
                }
            }
        }
        Ok(node)
    }

    pub fn children(&self) -> Vec<Cid> {
        match self {
            Self::Leaf(_) => Vec::new(),
            Self::File { links, .. } => links.clone(),
            Self::Directory(entries) => entries.iter().map(|e| e.cid).collect(),
        }
    }
}

/// Whether `name` can be used as a file name on every supported platform
/// without escaping the directory it is written to.
pub fn is_safe_name(name: &str) -> bool {
    const RESERVED: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if name.is_empty() || name.len() > 255 || name == "." || name == ".." {
        return false;
    }
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return false;
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    !RESERVED.contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::encode;

    fn entry(name: &str) -> DirEntry {
        DirEntry {
            name: name.into(),
            cid: Cid::of(b"x"),
            size: 1,
            is_dir: false,
        }
    }

    #[test]
    fn cid_text_round_trip_and_check() {
        let cid = Cid::of(b"data");
        assert_eq!(cid.to_string().parse::<Cid>().unwrap(), cid);
        assert!(cid.check(b"data").is_ok());
        assert!(cid.check(b"Data").is_err());
        assert!("abc".parse::<Cid>().is_err());
    }

    #[test]
    fn hostile_directories_are_rejected() {
        for names in [
            vec!["../evil"],
            vec![".."],
            vec!["a/b"],
            vec!["C:\\x"],
            vec!["nul.txt"],
            vec!["a", "a"],
            vec!["b", "a"],
            vec![""],
        ] {
            let node = Node::Directory(names.iter().map(|n| entry(n)).collect());
            assert!(Node::decode(&encode(&node).unwrap()).is_err(), "{names:?}");
        }
        let node = Node::Directory(vec![entry("a.html"), entry("çiçek.png")]);
        assert_eq!(Node::decode(&encode(&node).unwrap()).unwrap(), node);
    }
}
