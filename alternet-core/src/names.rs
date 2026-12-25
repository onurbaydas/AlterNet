//! Addresses typed by people, local petnames and trust.
//!
//! `alter://alice/blog` means the page `/blog` of whoever *you* call `alice`.
//! Names are never global: they come from the local list first, then from the
//! lists shared by people you trust (and, one step further, the people they
//! trust). `docs.alice` asks alice's key which key her subname `docs` belongs to.

use crate::error::{AlterNetError, Result};
use crate::identity::{Author, SCHEME};
use crate::record::is_valid_name;
use crate::util::{load_state, save_state};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How many steps of trust are followed when resolving a name.
pub const MAX_TRUST_DEPTH: usize = 2;
const MAX_LABELS: usize = 5;

/// A parsed, not yet resolved, address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// Subnames, nearest to the root first: `a.b.alice` → `["b", "a"]`.
    pub subnames: Vec<String>,
    pub root: Root,
    /// Percent-decoded path without query or fragment; always starts with `/`.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    Key(Author),
    Petname(String),
}

impl Address {
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let invalid = || AlterNetError::InvalidAddress(text.chars().take(120).collect());
        let rest = match text.split_once("://") {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("alter") => rest,
            Some(_) => return Err(invalid()),
            None => text,
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (host, tail) = rest.split_at(end);
        let path = tail.split(['?', '#']).next().unwrap_or("");
        let host = host.to_ascii_lowercase();
        let mut labels: Vec<&str> = host.split('.').collect();
        if labels.len() > MAX_LABELS {
            return Err(invalid());
        }
        let last = labels.pop().ok_or_else(invalid)?;
        let root = if Author::looks_like_host(last) {
            Root::Key(last.parse().map_err(|_| invalid())?)
        } else if is_valid_name(last) {
            Root::Petname(last.to_string())
        } else {
            return Err(invalid());
        };
        if !labels.iter().all(|l| is_valid_name(l)) {
            return Err(invalid());
        }
        let path = percent_decode(path).ok_or_else(invalid)?;
        Ok(Self {
            subnames: labels.into_iter().rev().map(str::to_string).collect(),
            root,
            path: if path.starts_with('/') {
                path
            } else {
                format!("/{path}")
            },
        })
    }
}

pub fn percent_decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            let hex = std::str::from_utf8(&hex).ok()?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok().filter(|s| !s.contains('\0'))
}

pub fn percent_encode(text: &str, keep: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || keep.contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `alter://<host><path>` with the path encoded.
pub fn site_uri(author: &Author, path: &str) -> String {
    let path = path.trim_start_matches('/');
    if path.is_empty() {
        return author.uri();
    }
    format!("{SCHEME}{}/{}", author.host(), percent_encode(path, b"/"))
}

/// Local petnames, trusted people and delegated subnames.
#[derive(Debug, Default)]
pub struct NameBook {
    path: PathBuf,
    state: State,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    names: BTreeMap<String, Author>,
    trusted: Vec<Author>,
    /// Subnames of our own address; `None` marks a withdrawn one.
    zones: BTreeMap<String, Option<Author>>,
    /// Bumped with every change, used as the sequence of published lists.
    revision: u64,
    /// Whether the user agreed to publish names and trust.
    shared: bool,
}

impl NameBook {
    pub fn open(path: PathBuf) -> Result<Self> {
        let state = load_state(&path)?;
        Ok(Self { path, state })
    }

    fn commit(&mut self) -> Result<()> {
        // Sequences also follow the clock, so a restored backup does not get stuck
        // behind records published before the restore.
        self.state.revision = (self.state.revision + 1).max(crate::util::now_secs());
        save_state(&self.path, &self.state)
    }

    pub fn names(&self) -> &BTreeMap<String, Author> {
        &self.state.names
    }

    pub fn trusted(&self) -> &[Author] {
        &self.state.trusted
    }

    pub fn zones(&self) -> &BTreeMap<String, Option<Author>> {
        &self.state.zones
    }

    pub fn revision(&self) -> u64 {
        self.state.revision
    }

    pub fn is_shared(&self) -> bool {
        self.state.shared
    }

    pub fn set_shared(&mut self, shared: bool) -> Result<()> {
        self.state.shared = shared;
        self.commit()
    }

    /// The petname given to `author`, if any.
    pub fn name_of(&self, author: &Author) -> Option<&str> {
        self.state
            .names
            .iter()
            .find(|(_, a)| *a == author)
            .map(|(n, _)| n.as_str())
    }

    pub fn set_name(&mut self, name: &str, author: Author) -> Result<()> {
        check_name(name)?;
        self.state.names.insert(name.to_string(), author);
        self.commit()
    }

    pub fn remove_name(&mut self, name: &str) -> Result<bool> {
        let removed = self.state.names.remove(name).is_some();
        if removed {
            self.commit()?;
        }
        Ok(removed)
    }

    pub fn set_trusted(&mut self, author: Author, trusted: bool) -> Result<()> {
        self.state.trusted.retain(|a| *a != author);
        if trusted {
            self.state.trusted.push(author);
        }
        self.commit()
    }

    pub fn set_zone(&mut self, subname: &str, target: Option<Author>) -> Result<()> {
        check_name(subname)?;
        self.state.zones.insert(subname.to_string(), target);
        self.commit()
    }
}

fn check_name(name: &str) -> Result<()> {
    if is_valid_name(name) {
        Ok(())
    } else {
        Err(AlterNetError::InvalidInput(
            "names are 1-40 characters: a-z, 0-9, `-` and `_`".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use libp2p::identity::Keypair;

    fn author() -> Author {
        Author::from_keypair(&Keypair::generate_ed25519())
    }

    #[test]
    fn addresses_parse() {
        let a = author();
        let parsed = Address::parse(&format!("ALTER://{}/a%20b/c?x=1#top", a.host())).unwrap();
        assert_eq!(parsed.root, Root::Key(a));
        assert_eq!(parsed.path, "/a b/c");
        let parsed = Address::parse("v2.docs.alice").unwrap();
        assert_eq!(parsed.root, Root::Petname("alice".into()));
        assert_eq!(parsed.subnames, ["docs", "v2"]);
        assert_eq!(parsed.path, "/");
        for bad in [
            "",
            "http://alice",
            "alter://",
            "alter://a b",
            "alter://a..b",
            "alice/%zz",
            "alice/%00",
            "alice/%+1",
        ] {
            assert!(Address::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn site_uri_round_trips() {
        let a = author();
        let uri = site_uri(&a, "/klasör/a b?.html");
        let parsed = Address::parse(&uri).unwrap();
        assert_eq!(parsed.path, "/klasör/a b?.html");
        assert_eq!(parsed.root, Root::Key(a));
    }

    #[test]
    fn book_persists_and_revision_grows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("names");
        let (a, b) = (author(), author());
        let mut book = NameBook::open(path.clone()).unwrap();
        book.set_name("alice", a).unwrap();
        let revision = book.revision();
        book.set_trusted(b, true).unwrap();
        assert!(book.revision() > revision);
        assert!(book.set_name("Not Valid", a).is_err());
        let book = NameBook::open(path).unwrap();
        assert_eq!(book.names()["alice"], a);
        assert_eq!(book.name_of(&a), Some("alice"));
        assert_eq!(book.trusted(), [b]);
    }
}
