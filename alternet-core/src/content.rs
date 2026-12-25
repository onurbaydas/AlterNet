//! Block storage and the conversion between directories and content graphs.

use crate::error::{AlterNetError, Result};
use crate::types::{
    CHUNK_SIZE, Cid, DirEntry, MAX_BLOCK_SIZE, MAX_DEPTH, MAX_DIR_ENTRIES, MAX_LINKS,
    MAX_SITE_BLOCKS, Node, is_safe_name,
};
use crate::util::{encode, write_atomic};
use crate::{crypto, util};
use async_trait::async_trait;
use futures::future::BoxFuture;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::io::AsyncReadExt;

/// Where blocks are read from: the local store, or the store backed by the network.
#[async_trait]
pub trait BlockSource: Send + Sync {
    /// Returns the verified block, or [`AlterNetError::BlockNotFound`].
    async fn block(&self, cid: &Cid) -> Result<Vec<u8>>;
}

/// Block store on the file system: `<root>/<first two hex digits>/<cid>`.
pub struct BlockStore {
    root: PathBuf,
    /// Upper bound for the sum of all blocks, in bytes.
    quota: u64,
    index: Mutex<Index>,
}

#[derive(Default)]
struct Index {
    sizes: HashMap<Cid, u64>,
    used: u64,
}

impl BlockStore {
    /// Opens the store and indexes the blocks already present.
    pub fn open(root: PathBuf, quota: u64) -> Result<Self> {
        util::create_private_dir(&root)?;
        let mut index = Index::default();
        for shard in std::fs::read_dir(&root)? {
            let shard = shard?;
            if !shard.file_type()?.is_dir() {
                continue;
            }
            for file in std::fs::read_dir(shard.path())? {
                let file = file?;
                let name = file.file_name();
                let name = name.to_string_lossy();
                if let Ok(cid) = name.parse::<Cid>() {
                    let size = file.metadata()?.len();
                    index.used += size;
                    index.sizes.insert(cid, size);
                } else if name.starts_with(".tmp-") {
                    // Left over from an interrupted write.
                    let _ = std::fs::remove_file(file.path());
                }
            }
        }
        Ok(Self {
            root,
            quota,
            index: Mutex::new(index),
        })
    }

    fn index(&self) -> std::sync::MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn path(&self, cid: &Cid) -> PathBuf {
        let hex = cid.to_string();
        self.root.join(&hex[..2]).join(hex)
    }

    pub fn quota(&self) -> u64 {
        self.quota
    }

    pub fn used(&self) -> u64 {
        self.index().used
    }

    pub fn has(&self, cid: &Cid) -> bool {
        self.index().sizes.contains_key(cid)
    }

    pub fn cids(&self) -> Vec<Cid> {
        self.index().sizes.keys().copied().collect()
    }

    pub async fn put(&self, data: Vec<u8>) -> Result<Cid> {
        if data.len() > MAX_BLOCK_SIZE {
            return Err(AlterNetError::InvalidInput("block is too large".into()));
        }
        let cid = Cid::of(&data);
        let size = data.len() as u64;
        {
            // Reserve the space first, so parallel writers cannot exceed the quota.
            let mut index = self.index();
            if index.sizes.contains_key(&cid) {
                return Ok(cid);
            }
            if index.used + size > self.quota {
                return Err(AlterNetError::QuotaExceeded {
                    used: index.used,
                    quota: self.quota,
                });
            }
            index.used += size;
        }
        let path = self.path(&cid);
        let written = tokio::task::spawn_blocking(move || write_atomic(&path, &data))
            .await
            .map_err(|e| AlterNetError::Io(std::io::Error::other(e)))
            .and_then(|r| r);
        let mut index = self.index();
        // A parallel writer of the same block may have counted it already.
        if written.is_err() || index.sizes.insert(cid, size).is_some() {
            index.used -= size;
        }
        written.map(|()| cid)
    }

    /// Returns the block, or `None`. A damaged file is removed, so it can be fetched again.
    pub async fn get(&self, cid: &Cid) -> Result<Option<Vec<u8>>> {
        if !self.has(cid) {
            return Ok(None);
        }
        match tokio::fs::read(self.path(cid)).await {
            Ok(data) if cid.check(&data).is_ok() => Ok(Some(data)),
            Ok(_) => {
                tracing::warn!(%cid, "removing damaged block");
                self.remove(cid).await?;
                Ok(None)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.remove(cid).await?;
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Deletes a block and returns the number of bytes freed.
    pub async fn remove(&self, cid: &Cid) -> Result<u64> {
        let freed = {
            let mut index = self.index();
            let size = index.sizes.remove(cid).unwrap_or(0);
            index.used -= size;
            size
        };
        match tokio::fs::remove_file(self.path(cid)).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(freed),
        }
    }
}

#[async_trait]
impl BlockSource for BlockStore {
    async fn block(&self, cid: &Cid) -> Result<Vec<u8>> {
        self.get(cid)
            .await?
            .ok_or_else(|| AlterNetError::BlockNotFound(cid.to_string()))
    }
}

/// Result of importing a file or directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Imported {
    pub root: Cid,
    pub files: usize,
    pub bytes: u64,
}

/// Stores `path` (a directory, or a single file that becomes `index.html` or keeps
/// its name) and returns the root of the resulting graph. With `key`, file
/// data is encrypted; names and sizes are not.
///
/// Hidden files and symbolic links are skipped, so nothing outside the chosen
/// directory and no `.git` or `.env` is published by accident.
pub async fn import(
    store: &BlockStore,
    path: &Path,
    key: Option<&crypto::SecretKey>,
) -> Result<Imported> {
    let meta = tokio::fs::metadata(path).await?;
    let mut stats = Imported {
        root: Cid([0; 32]),
        files: 0,
        bytes: 0,
    };
    if meta.is_dir() {
        stats.root = import_dir(store, path, key, &mut stats, 0).await?.0;
        if stats.files == 0 {
            return Err(AlterNetError::InvalidInput(format!(
                "{} contains no files to publish",
                path.display()
            )));
        }
    } else {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| is_safe_name(n))
            .ok_or_else(|| AlterNetError::InvalidInput("unsupported file name".into()))?;
        let is_html = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("html" | "htm")
        );
        let name = if is_html { "index.html" } else { name }.to_string();
        let (cid, size) = import_file(store, path, key, &mut stats).await?;
        let entry = DirEntry {
            name,
            cid,
            size,
            is_dir: false,
        };
        stats.root = store.put(encode(&Node::Directory(vec![entry]))?).await?;
    }
    Ok(stats)
}

fn import_dir<'a>(
    store: &'a BlockStore,
    dir: &'a Path,
    key: Option<&'a crypto::SecretKey>,
    stats: &'a mut Imported,
    depth: usize,
) -> BoxFuture<'a, Result<(Cid, u64)>> {
    Box::pin(async move {
        if depth >= MAX_DEPTH {
            return Err(AlterNetError::InvalidInput(
                "directories are nested too deeply".into(),
            ));
        }
        let mut entries = Vec::new();
        let mut reader = tokio::fs::read_dir(dir).await?;
        while let Some(item) = reader.next_entry().await? {
            let kind = item.file_type().await?;
            let name = item.file_name();
            let Some(name) = name.to_str().map(str::to_string) else {
                return Err(AlterNetError::InvalidInput(format!(
                    "{} is not valid Unicode",
                    item.path().display()
                )));
            };
            if name.starts_with('.') {
                continue;
            }
            if kind.is_symlink() {
                tracing::warn!(path = %item.path().display(), "skipping symbolic link");
                continue;
            }
            if !is_safe_name(&name) {
                return Err(AlterNetError::InvalidInput(format!(
                    "`{name}` cannot be used as a file name on every platform"
                )));
            }
            let path = item.path();
            let (cid, size) = if kind.is_dir() {
                import_dir(store, &path, key, stats, depth + 1).await?
            } else if kind.is_file() {
                import_file(store, &path, key, stats).await?
            } else {
                continue;
            };
            entries.push(DirEntry {
                name,
                cid,
                size,
                is_dir: kind.is_dir(),
            });
        }
        if entries.len() > MAX_DIR_ENTRIES {
            return Err(AlterNetError::InvalidInput(format!(
                "{} has more than {MAX_DIR_ENTRIES} entries",
                dir.display()
            )));
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let size = entries.iter().map(|e| e.size).sum();
        Ok((store.put(encode(&Node::Directory(entries))?).await?, size))
    })
}

async fn import_file(
    store: &BlockStore,
    path: &Path,
    key: Option<&crypto::SecretKey>,
    stats: &mut Imported,
) -> Result<(Cid, u64)> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut links = Vec::new();
    let mut size = 0u64;
    loop {
        let mut chunk = Vec::with_capacity(CHUNK_SIZE);
        (&mut file)
            .take(CHUNK_SIZE as u64)
            .read_to_end(&mut chunk)
            .await?;
        if chunk.is_empty() && !links.is_empty() {
            break;
        }
        let last = chunk.len() < CHUNK_SIZE;
        size += chunk.len() as u64;
        let data = match key {
            Some(key) => crypto::seal(key, &chunk)?,
            None => chunk,
        };
        links.push(store.put(encode(&Node::Leaf(data))?).await?);
        if last {
            break;
        }
    }
    // Group the parts level by level until a single node remains.
    while links.len() > 1 {
        let mut parents = Vec::with_capacity(links.len().div_ceil(MAX_LINKS));
        for group in links.chunks(MAX_LINKS) {
            let node = Node::File {
                links: group.to_vec(),
                size,
            };
            parents.push(store.put(encode(&node)?).await?);
        }
        links = parents;
    }
    stats.files += 1;
    stats.bytes += size;
    Ok((links[0], size))
}

/// Reads a whole file. `limit` bounds the memory a hostile site can make us use.
pub async fn read_file(
    source: &dyn BlockSource,
    cid: &Cid,
    key: Option<&crypto::SecretKey>,
    limit: u64,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    stream_file(source, cid, key, limit, 0, &mut |chunk| {
        out.extend_from_slice(chunk);
        Ok(())
    })
    .await?;
    Ok(out)
}

type Sink<'a> = &'a mut (dyn FnMut(&[u8]) -> Result<()> + Send);

/// Feeds the file data to `sink` in order and returns the number of bytes remaining of `limit`.
fn stream_file<'a>(
    source: &'a dyn BlockSource,
    cid: &'a Cid,
    key: Option<&'a crypto::SecretKey>,
    limit: u64,
    depth: usize,
    sink: Sink<'a>,
) -> BoxFuture<'a, Result<u64>> {
    Box::pin(async move {
        // Three levels of 4096 links already hold far more than any site may.
        if depth > 3 {
            return Err(AlterNetError::DagCorrupted(
                "file is nested too deeply".into(),
            ));
        }
        match Node::decode(&source.block(cid).await?)? {
            Node::Leaf(data) => {
                let plain = match key {
                    Some(key) => crypto::open(key, &data)?,
                    None => data,
                };
                let left = limit
                    .checked_sub(plain.len() as u64)
                    .ok_or_else(|| AlterNetError::InvalidInput("file is too large".into()))?;
                sink(&plain)?;
                Ok(left)
            }
            Node::File { links, .. } => {
                let mut left = limit;
                for link in &links {
                    left = stream_file(source, link, key, left, depth + 1, sink).await?;
                }
                Ok(left)
            }
            Node::Directory(_) => Err(AlterNetError::DagCorrupted(
                "directory inside a file".into(),
            )),
        }
    })
}

/// What a path inside a site points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    File { cid: Cid, size: u64, name: String },
    Directory { entries: Vec<DirEntry> },
}

/// Follows `path` (percent-decoded, `/`-separated) from the site root.
/// A directory containing `index.html` resolves to that file.
pub async fn locate(source: &dyn BlockSource, root: &Cid, path: &str) -> Result<Located> {
    let missing = || AlterNetError::NotFound(format!("/{}", path.trim_start_matches('/')));
    let mut cid = *root;
    let mut depth = 0;
    for part in path.split('/').filter(|p| !p.is_empty()) {
        depth += 1;
        if depth > MAX_DEPTH {
            return Err(missing());
        }
        let Node::Directory(entries) = Node::decode(&source.block(&cid).await?)? else {
            return Err(missing());
        };
        let entry = entries
            .into_iter()
            .find(|e| e.name == part)
            .ok_or_else(missing)?;
        if !entry.is_dir {
            // Only valid as the last component.
            let mut rest = path.split('/').filter(|p| !p.is_empty()).skip(depth);
            if rest.next().is_some() {
                return Err(missing());
            }
            return Ok(Located::File {
                cid: entry.cid,
                size: entry.size,
                name: entry.name,
            });
        }
        cid = entry.cid;
    }
    let Node::Directory(entries) = Node::decode(&source.block(&cid).await?)? else {
        return Err(AlterNetError::DagCorrupted(
            "site root is not a directory".into(),
        ));
    };
    match entries.iter().find(|e| e.name == "index.html" && !e.is_dir) {
        Some(index) => Ok(Located::File {
            cid: index.cid,
            size: index.size,
            name: index.name.clone(),
        }),
        None => Ok(Located::Directory { entries }),
    }
}

/// Writes the site to `dest`, which must not exist yet or be an empty directory.
pub async fn export(
    source: &dyn BlockSource,
    root: &Cid,
    dest: &Path,
    key: Option<&crypto::SecretKey>,
) -> Result<()> {
    if let Ok(mut existing) = tokio::fs::read_dir(dest).await
        && existing.next_entry().await?.is_some()
    {
        return Err(AlterNetError::InvalidInput(format!(
            "{} is not empty",
            dest.display()
        )));
    }
    export_dir(source, root, dest, key, 0).await
}

fn export_dir<'a>(
    source: &'a dyn BlockSource,
    cid: &'a Cid,
    dest: &'a Path,
    key: Option<&'a crypto::SecretKey>,
    depth: usize,
) -> BoxFuture<'a, Result<()>> {
    Box::pin(async move {
        if depth >= MAX_DEPTH {
            return Err(AlterNetError::DagCorrupted(
                "directories are nested too deeply".into(),
            ));
        }
        // `Node::decode` has already refused names that could leave `dest`.
        let Node::Directory(entries) = Node::decode(&source.block(cid).await?)? else {
            return Err(AlterNetError::DagCorrupted("expected a directory".into()));
        };
        tokio::fs::create_dir_all(dest).await?;
        for entry in entries {
            let target = dest.join(&entry.name);
            if entry.is_dir {
                export_dir(source, &entry.cid, &target, key, depth + 1).await?;
            } else {
                // `create_new` never follows or overwrites something already there.
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)?;
                stream_file(source, &entry.cid, key, u64::MAX, 0, &mut |chunk| {
                    use std::io::Write;
                    Ok(file.write_all(chunk)?)
                })
                .await?;
            }
        }
        Ok(())
    })
}

/// Collects every block reachable from `root`, including the root itself.
pub async fn walk(source: &dyn BlockSource, root: &Cid) -> Result<Vec<Cid>> {
    let mut seen = HashSet::from([*root]);
    let mut queue = vec![*root];
    let mut out = Vec::new();
    while let Some(cid) = queue.pop() {
        out.push(cid);
        for child in Node::decode(&source.block(&cid).await?)?.children() {
            if seen.insert(child) {
                queue.push(child);
            }
        }
        if seen.len() > MAX_SITE_BLOCKS {
            return Err(AlterNetError::DagCorrupted(
                "site has too many blocks".into(),
            ));
        }
    }
    Ok(out)
}

/// Media type by file extension.
pub fn media_type(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    match extension.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "txt" | "log" => "text/plain; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "xml" => "application/xml",
        "csv" => "text/csv; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store(dir: &Path, quota: u64) -> BlockStore {
        BlockStore::open(dir.join("blocks"), quota).unwrap()
    }

    #[tokio::test]
    async fn store_counts_reopens_and_heals() {
        let dir = tempdir().unwrap();
        let s = store(dir.path(), 1 << 20);
        let cid = s.put(b"hello".to_vec()).await.unwrap();
        s.put(b"hello".to_vec()).await.unwrap();
        assert_eq!(s.used(), 5);
        let s = store(dir.path(), 1 << 20);
        assert_eq!(s.used(), 5);
        assert_eq!(s.get(&cid).await.unwrap().unwrap(), b"hello");
        std::fs::write(s.path(&cid), b"hacked").unwrap();
        assert!(s.get(&cid).await.unwrap().is_none());
        assert_eq!(s.used(), 0);
    }

    #[tokio::test]
    async fn quota_is_enforced() {
        let dir = tempdir().unwrap();
        let s = store(dir.path(), 8);
        s.put(vec![1; 6]).await.unwrap();
        assert!(matches!(
            s.put(vec![2; 6]).await,
            Err(AlterNetError::QuotaExceeded { .. })
        ));
        s.put(vec![3; 2]).await.unwrap();
    }

    async fn sample_site(dir: &Path) -> PathBuf {
        let site = dir.join("site");
        std::fs::create_dir_all(site.join("img")).unwrap();
        std::fs::write(site.join("index.html"), "<h1>hi</h1>").unwrap();
        std::fs::write(site.join("empty.txt"), "").unwrap();
        let big: Vec<u8> = (0..CHUNK_SIZE * 2 + 17).map(|i| (i % 251) as u8).collect();
        std::fs::write(site.join("img/big.bin"), big).unwrap();
        std::fs::write(site.join(".env"), "SECRET").unwrap();
        site
    }

    #[tokio::test]
    async fn import_export_round_trip_plain_and_encrypted() {
        let dir = tempdir().unwrap();
        let site = sample_site(dir.path()).await;
        for (i, key) in [None, Some(crypto::SecretKey::new([7; 32]))]
            .iter()
            .enumerate()
        {
            let s = store(&dir.path().join(format!("s{i}")), 1 << 30);
            let imported = import(&s, &site, key.as_ref()).await.unwrap();
            assert_eq!(imported.files, 3);
            let out = dir.path().join(format!("out{i}"));
            export(&s, &imported.root, &out, key.as_ref())
                .await
                .unwrap();
            for file in ["index.html", "empty.txt", "img/big.bin"] {
                assert_eq!(
                    std::fs::read(out.join(file)).unwrap(),
                    std::fs::read(site.join(file)).unwrap()
                );
            }
            assert!(!out.join(".env").exists(), "hidden files are not published");
            assert!(
                export(&s, &imported.root, &out, key.as_ref())
                    .await
                    .is_err()
            );
            assert_eq!(
                walk(&s, &imported.root).await.unwrap().len(),
                s.cids().len()
            );
        }
    }

    #[tokio::test]
    async fn identical_content_has_identical_root() {
        let dir = tempdir().unwrap();
        let site = sample_site(dir.path()).await;
        let a = import(&store(&dir.path().join("a"), 1 << 30), &site, None)
            .await
            .unwrap();
        let b = import(&store(&dir.path().join("b"), 1 << 30), &site, None)
            .await
            .unwrap();
        assert_eq!(a, b);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn symlinks_are_not_followed() {
        let dir = tempdir().unwrap();
        let site = sample_site(dir.path()).await;
        std::fs::write(dir.path().join("private"), "secret").unwrap();
        std::os::unix::fs::symlink(dir.path().join("private"), site.join("link")).unwrap();
        let s = store(dir.path(), 1 << 30);
        let imported = import(&s, &site, None).await.unwrap();
        assert!(locate(&s, &imported.root, "link").await.is_err());
    }

    #[tokio::test]
    async fn locate_follows_paths_and_index() {
        let dir = tempdir().unwrap();
        let s = store(dir.path(), 1 << 30);
        let site = sample_site(dir.path()).await;
        let root = import(&s, &site, None).await.unwrap().root;
        let Located::File { name, cid, .. } = locate(&s, &root, "/").await.unwrap() else {
            panic!("expected index.html");
        };
        assert_eq!(name, "index.html");
        assert_eq!(
            read_file(&s, &cid, None, 1000).await.unwrap(),
            b"<h1>hi</h1>"
        );
        assert!(read_file(&s, &cid, None, 3).await.is_err());
        assert!(matches!(
            locate(&s, &root, "img/").await.unwrap(),
            Located::Directory { entries } if entries.len() == 1
        ));
        for bad in ["missing", "../x", "index.html/x", "img/../index.html"] {
            assert!(locate(&s, &root, bad).await.is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn wrong_key_does_not_decrypt() {
        let dir = tempdir().unwrap();
        let s = store(dir.path(), 1 << 30);
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "secret").unwrap();
        let key = crypto::SecretKey::new([1; 32]);
        let root = import(&s, &file, Some(&key)).await.unwrap().root;
        let Located::Directory { entries } = locate(&s, &root, "").await.unwrap() else {
            panic!()
        };
        let cid = entries[0].cid;
        assert_eq!(
            read_file(&s, &cid, Some(&key), 100).await.unwrap(),
            b"secret"
        );
        let wrong = crypto::SecretKey::new([2; 32]);
        assert!(read_file(&s, &cid, Some(&wrong), 100).await.is_err());
    }
}
