//! What this device publishes, keeps for others, and remembers about sites.

use crate::error::{AlterNetError, Result};
use crate::identity::Author;
use crate::record::{Manifest, RecordKind, SignedRecord};
use crate::types::Cid;
use crate::util::{load_state, now_secs, save_state};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

/// A site kept on this device and served to others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub author: Author,
    /// The version whose blocks are stored completely.
    pub record: SignedRecord,
    pub blocks: Vec<Cid>,
    pub pinned_at: u64,
}

impl Pin {
    pub fn manifest(&self) -> Result<Manifest> {
        self.record.payload()
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    pins: BTreeMap<Author, Pin>,
    /// Newest manifest seen per site. Older ones are refused from then on.
    seen: BTreeMap<Author, SignedRecord>,
}

/// Manifests remembered for sites that are not pinned.
const MAX_SEEN: usize = 5000;

#[derive(Debug, Default)]
pub struct Library {
    path: PathBuf,
    state: State,
    /// Blocks of all pins. Only these are served, so other peers cannot probe
    /// which sites were merely visited.
    shared: HashSet<Cid>,
}

impl Library {
    pub fn open(path: PathBuf) -> Result<Self> {
        let state: State = load_state(&path)?;
        let mut library = Self {
            path,
            state,
            shared: HashSet::new(),
        };
        library.rebuild_shared();
        Ok(library)
    }

    fn rebuild_shared(&mut self) {
        self.shared = self
            .state
            .pins
            .values()
            .flat_map(|p| p.blocks.iter().copied())
            .collect();
    }

    fn save(&self) -> Result<()> {
        save_state(&self.path, &self.state)
    }

    /// Checks a manifest against the newest one seen and remembers it.
    /// Returns the manifest that is current afterwards: an older one offered by
    /// the network never replaces a newer one.
    pub fn observe(&mut self, record: SignedRecord) -> Result<SignedRecord> {
        if record.kind != RecordKind::Manifest {
            return Err(AlterNetError::RecordRejected("not a manifest".into()));
        }
        record.verify()?;
        match self.state.seen.get(&record.author) {
            Some(known) if !record.supersedes(known) => Ok(known.clone()),
            _ => {
                if self.state.seen.len() >= MAX_SEEN
                    && let Some(oldest) = self
                        .state
                        .seen
                        .values()
                        .filter(|r| !self.state.pins.contains_key(&r.author))
                        .min_by_key(|r| r.issued_at)
                        .map(|r| r.author)
                {
                    self.state.seen.remove(&oldest);
                }
                self.state.seen.insert(record.author, record.clone());
                self.save()?;
                Ok(record)
            }
        }
    }

    pub fn latest(&self, author: &Author) -> Option<&SignedRecord> {
        self.state.seen.get(author)
    }

    /// Sequence number for the next version of our own site.
    pub fn next_sequence(&self, author: &Author) -> u64 {
        self.latest(author).map_or(1, |r| r.sequence + 1)
    }

    pub fn pin(&mut self, record: SignedRecord, blocks: Vec<Cid>) -> Result<()> {
        let author = record.author;
        let pinned_at = self
            .state
            .pins
            .get(&author)
            .map_or_else(now_secs, |p| p.pinned_at);
        self.state.pins.insert(
            author,
            Pin {
                author,
                record,
                blocks,
                pinned_at,
            },
        );
        self.rebuild_shared();
        self.save()
    }

    pub fn unpin(&mut self, author: &Author) -> Result<bool> {
        let removed = self.state.pins.remove(author).is_some();
        if removed {
            self.rebuild_shared();
            self.save()?;
        }
        Ok(removed)
    }

    pub fn pins(&self) -> impl Iterator<Item = &Pin> {
        self.state.pins.values()
    }

    pub fn get_pin(&self, author: &Author) -> Option<&Pin> {
        self.state.pins.get(author)
    }

    pub fn is_shared(&self, cid: &Cid) -> bool {
        self.shared.contains(cid)
    }

    /// Forgets which sites were visited. Pins and `keep` stay.
    pub fn forget_visited(&mut self, keep: &Author) -> Result<()> {
        let pins = &self.state.pins;
        self.state
            .seen
            .retain(|author, _| author == keep || pins.contains_key(author));
        self.save()
    }

    /// Pinned manifests carrying `tag`.
    pub fn tagged(&self, tag: &str) -> Vec<SignedRecord> {
        self.pins()
            .filter(|p| {
                p.manifest()
                    .is_ok_and(|m| m.meta.tags.iter().any(|t| t == tag))
            })
            .map(|p| p.record.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::SiteMeta;
    use libp2p::identity::Keypair;

    fn record(kp: &Keypair, seq: u64, tag: &str) -> SignedRecord {
        let manifest = Manifest {
            root: Cid::of(&seq.to_le_bytes()),
            meta: SiteMeta {
                tags: vec![tag.into()],
                ..Default::default()
            },
        };
        SignedRecord::create(kp, RecordKind::Manifest, "", seq, &manifest).unwrap()
    }

    #[test]
    fn rollback_is_refused_across_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let kp = Keypair::generate_ed25519();
        let author = Author::from_keypair(&kp);
        let (old, new) = (record(&kp, 1, "a"), record(&kp, 2, "a"));
        let mut lib = Library::open(path.clone()).unwrap();
        assert_eq!(lib.observe(old.clone()).unwrap(), old);
        assert_eq!(lib.observe(new.clone()).unwrap(), new);
        let mut lib = Library::open(path).unwrap();
        assert_eq!(lib.observe(old).unwrap(), new, "newer version stays");
        assert_eq!(lib.next_sequence(&author), 3);
    }

    #[test]
    fn only_pinned_blocks_are_shared() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::open(dir.path().join("library")).unwrap();
        let kp = Keypair::generate_ed25519();
        let (a, b) = (Cid::of(b"a"), Cid::of(b"b"));
        lib.pin(record(&kp, 1, "blog"), vec![a]).unwrap();
        assert!(lib.is_shared(&a) && !lib.is_shared(&b));
        assert_eq!(lib.tagged("blog").len(), 1);
        assert_eq!(lib.tagged("news").len(), 0);
        assert!(lib.unpin(&Author::from_keypair(&kp)).unwrap());
        assert!(!lib.is_shared(&a));
    }
}
