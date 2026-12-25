//! Boards: public discussion threads without a server.
//!
//! A board is a grow-only set of posts identified by its name. Every post is
//! signed by its author and carries a small proof of work. Because merging is a
//! set union, replicas that have seen the same posts are identical, no matter in
//! which order they arrived. Nobody can delete a post for everyone; hiding an
//! author is a local decision.

use crate::error::{AlterNetError, Result};
use crate::identity::{self, Author};
use crate::record::is_valid_name;
use crate::types::Cid;
use crate::util::{create_private_dir, encode, load_state, now_secs, save_state};
use libp2p::identity::Keypair;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Leading zero bits required of a post id (about 65 000 hashes, a few milliseconds).
pub const POW_BITS: u32 = 16;
pub const MAX_TITLE: usize = 200;
pub const MAX_BODY: usize = 8 * 1024;
/// Posts kept per board; the oldest are dropped first.
pub const MAX_POSTS: usize = 2000;
/// Posts kept per author and board, so one author cannot push everyone else out.
pub const MAX_POSTS_PER_AUTHOR: usize = 200;
/// Text kept per board.
pub const MAX_BOARD_BYTES: usize = 4 * 1024 * 1024;
const SIGNING_DOMAIN: &str = "alternet board post v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub board: String,
    pub author: Author,
    /// Post this one replies to.
    pub parent: Option<Cid>,
    pub title: String,
    pub body: String,
    pub created_at: u64,
    pub nonce: u64,
    #[serde(with = "serde_bytes")]
    pub signature: Vec<u8>,
}

impl Post {
    /// Creates, mines and signs a post. CPU-bound: call from a blocking context.
    pub fn create(
        keypair: &Keypair,
        board: &str,
        parent: Option<Cid>,
        title: &str,
        body: &str,
    ) -> Result<Self> {
        let mut post = Self {
            board: board.to_string(),
            author: Author::from_keypair(keypair),
            parent,
            title: title.trim().to_string(),
            body: body.trim().to_string(),
            created_at: now_secs(),
            nonce: 0,
            signature: Vec::new(),
        };
        post.check_fields()?;
        let prefix = post.prefix_hasher()?;
        while leading_zeros(&id_with(&prefix, post.nonce)) < POW_BITS {
            post.nonce += 1;
        }
        post.signature = identity::sign(keypair, SIGNING_DOMAIN, &post.id()?.0)?;
        Ok(post)
    }

    fn prefix_hasher(&self) -> Result<blake3::Hasher> {
        let mut hasher = blake3::Hasher::new_derive_key("alternet board post id v1");
        hasher.update(&encode(&(
            &self.board,
            &self.author,
            &self.parent,
            &self.title,
            &self.body,
            self.created_at,
        ))?);
        Ok(hasher)
    }

    pub fn id(&self) -> Result<Cid> {
        Ok(id_with(&self.prefix_hasher()?, self.nonce))
    }

    fn text_len(&self) -> usize {
        self.title.len() + self.body.len()
    }

    fn check_fields(&self) -> Result<()> {
        let fail = |what: &str| Err(AlterNetError::InvalidInput(what.to_string()));
        if !is_valid_name(&self.board) {
            return fail("board names are 1-40 characters: a-z, 0-9, `-` and `_`");
        }
        if self.body.is_empty() {
            return fail("the message is empty");
        }
        if self.title.len() > MAX_TITLE || self.body.len() > MAX_BODY {
            return fail("the message is too long");
        }
        Ok(())
    }

    pub fn verify(&self) -> Result<Cid> {
        self.check_fields()?;
        if self.created_at > now_secs() + 600 {
            return Err(AlterNetError::RecordRejected("dated in the future".into()));
        }
        let id = self.id()?;
        if leading_zeros(&id) < POW_BITS {
            return Err(AlterNetError::RecordRejected(
                "missing proof of work".into(),
            ));
        }
        identity::verify(&self.author, SIGNING_DOMAIN, &id.0, &self.signature)?;
        Ok(id)
    }
}

fn id_with(prefix: &blake3::Hasher, nonce: u64) -> Cid {
    let mut hasher = prefix.clone();
    hasher.update(&nonce.to_le_bytes());
    Cid(*hasher.finalize().as_bytes())
}

fn leading_zeros(id: &Cid) -> u32 {
    let mut zeros = 0;
    for byte in id.0 {
        zeros += byte.leading_zeros();
        if byte != 0 {
            break;
        }
    }
    zeros
}

/// The posts of one board, sorted by time and id.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Board {
    posts: BTreeMap<(u64, Cid), Post>,
}

impl Board {
    /// Adds a verified post. Returns whether it was new.
    pub fn insert(&mut self, post: Post) -> Result<bool> {
        let id = post.verify()?;
        let key = (post.created_at, id);
        if self.posts.contains_key(&key) {
            return Ok(false);
        }
        let author = post.author;
        self.posts.insert(key, post);
        let own: Vec<_> = self
            .posts
            .iter()
            .filter(|(_, p)| p.author == author)
            .map(|(k, _)| *k)
            .collect();
        if own.len() > MAX_POSTS_PER_AUTHOR {
            self.posts.remove(&own[0]);
        }
        let mut bytes: usize = self.posts.values().map(Post::text_len).sum();
        while self.posts.len() > MAX_POSTS || bytes > MAX_BOARD_BYTES {
            let Some((_, dropped)) = self.posts.pop_first() else {
                break;
            };
            bytes -= dropped.text_len();
        }
        Ok(self.posts.contains_key(&key))
    }

    pub fn posts(&self) -> impl DoubleEndedIterator<Item = (&Cid, &Post)> {
        self.posts.iter().map(|((_, id), post)| (id, post))
    }

    pub fn len(&self) -> usize {
        self.posts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.posts.is_empty()
    }
}

/// Boards this device follows. Only these are stored and served to others.
#[derive(Debug, Default)]
pub struct BoardStore {
    dir: PathBuf,
    boards: BTreeMap<String, Board>,
    hidden: BTreeSet<Author>,
}

pub const MAX_BOARDS: usize = 64;

impl BoardStore {
    pub fn open(dir: PathBuf) -> Result<Self> {
        create_private_dir(&dir)?;
        let names: BTreeSet<String> = load_state(&dir.join("FOLLOWED"))?;
        let mut boards = BTreeMap::new();
        for name in names.into_iter().filter(|n| is_valid_name(n)) {
            let board = load_state(&dir.join(format!("{name}.board")))?;
            boards.insert(name, board);
        }
        let hidden = load_state(&dir.join("HIDDEN"))?;
        Ok(Self {
            dir,
            boards,
            hidden,
        })
    }

    fn save_followed(&self) -> Result<()> {
        let names: BTreeSet<&String> = self.boards.keys().collect();
        save_state(&self.dir.join("FOLLOWED"), &names)
    }

    fn save_board(&self, name: &str) -> Result<()> {
        save_state(&self.dir.join(format!("{name}.board")), &self.boards[name])
    }

    pub fn follow(&mut self, name: &str) -> Result<()> {
        if !is_valid_name(name) {
            return Err(AlterNetError::InvalidInput(
                "board names are 1-40 characters: a-z, 0-9, `-` and `_`".into(),
            ));
        }
        if self.boards.contains_key(name) {
            return Ok(());
        }
        if self.boards.len() >= MAX_BOARDS {
            return Err(AlterNetError::InvalidInput(format!(
                "at most {MAX_BOARDS} boards can be followed"
            )));
        }
        self.boards.insert(name.to_string(), Board::default());
        self.save_board(name)?;
        self.save_followed()
    }

    pub fn unfollow(&mut self, name: &str) -> Result<bool> {
        let removed = self.boards.remove(name).is_some();
        if removed {
            self.save_followed()?;
            let _ = std::fs::remove_file(self.dir.join(format!("{name}.board")));
        }
        Ok(removed)
    }

    pub fn followed(&self) -> Vec<String> {
        self.boards.keys().cloned().collect()
    }

    pub fn get(&self, name: &str) -> Option<&Board> {
        self.boards.get(name)
    }

    /// Merges posts into a followed board. Invalid posts and posts of hidden
    /// authors are skipped. Returns how many were new.
    pub fn merge(&mut self, name: &str, posts: Vec<Post>) -> Result<usize> {
        let Some(board) = self.boards.get_mut(name) else {
            return Ok(0);
        };
        let mut added = 0;
        for post in posts {
            if post.board != name || self.hidden.contains(&post.author) {
                continue;
            }
            match board.insert(post) {
                Ok(true) => added += 1,
                Ok(false) => {}
                Err(e) => tracing::debug!("ignoring invalid post: {e}"),
            }
        }
        if added > 0 {
            self.save_board(name)?;
        }
        Ok(added)
    }

    pub fn hide(&mut self, author: Author, hidden: bool) -> Result<()> {
        if hidden {
            self.hidden.insert(author);
            let names: Vec<String> = self.boards.keys().cloned().collect();
            for name in names {
                let board = self.boards.get_mut(&name).expect("listed above");
                board.posts.retain(|_, p| p.author != author);
                self.save_board(&name)?;
            }
        } else {
            self.hidden.remove(&author);
        }
        save_state(&self.dir.join("HIDDEN"), &self.hidden)
    }

    pub fn hidden(&self) -> impl Iterator<Item = &Author> {
        self.hidden.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(kp: &Keypair, body: &str) -> Post {
        Post::create(kp, "general", None, "", body).unwrap()
    }

    #[test]
    fn replicas_converge_in_any_order() {
        let (a, b) = (Keypair::generate_ed25519(), Keypair::generate_ed25519());
        let posts = [post(&a, "one"), post(&b, "two"), post(&a, "three")];
        let (mut x, mut y) = (Board::default(), Board::default());
        for p in &posts {
            assert!(x.insert(p.clone()).unwrap());
            assert!(!x.insert(p.clone()).unwrap());
        }
        for p in posts.iter().rev() {
            y.insert(p.clone()).unwrap();
        }
        assert!(x.posts().eq(y.posts()));
        assert_eq!(x.len(), 3);
    }

    #[test]
    fn forged_or_unmined_posts_are_rejected() {
        let kp = Keypair::generate_ed25519();
        let good = post(&kp, "hello");
        let mut edited = good.clone();
        edited.body = "changed".into();
        let mut stolen = good.clone();
        stolen.author = Author::from_keypair(&Keypair::generate_ed25519());
        let mut nonce = good.clone();
        nonce.nonce += 1;
        for bad in [edited, stolen, nonce] {
            assert!(Board::default().insert(bad).is_err());
        }
        assert!(Post::create(&kp, "general", None, "", "  ").is_err());
        assert!(Post::create(&kp, "Bad Name", None, "", "x").is_err());
    }

    #[test]
    fn store_only_accepts_followed_boards_and_hides_authors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("boards");
        let kp = Keypair::generate_ed25519();
        let mut store = BoardStore::open(path.clone()).unwrap();
        assert_eq!(store.merge("general", vec![post(&kp, "x")]).unwrap(), 0);
        store.follow("general").unwrap();
        assert_eq!(store.merge("general", vec![post(&kp, "x")]).unwrap(), 1);
        store.follow("other").unwrap();
        assert_eq!(store.merge("other", vec![post(&kp, "y")]).unwrap(), 0);
        let mut store = BoardStore::open(path).unwrap();
        assert_eq!(store.get("general").unwrap().len(), 1);
        store.hide(Author::from_keypair(&kp), true).unwrap();
        assert_eq!(store.get("general").unwrap().len(), 0);
        assert_eq!(store.merge("general", vec![post(&kp, "z")]).unwrap(), 0);
    }
}
