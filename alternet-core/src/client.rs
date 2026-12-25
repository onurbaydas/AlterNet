//! Everything a program needs to use AlterNet, in one place.
//!
//! [`Client::open`] works offline; [`Client::go_online`] starts the node and
//! the background upkeep. Only one process can use a data directory at a time.

use crate::apps::{self, AppManifest, AppStorage, Capability, PageReader, RunInput, RunOutput};
use crate::board::{Board, BoardStore, Post};
use crate::config::{Config, Privacy};
use crate::content::{self, BlockSource, BlockStore, Located};
use crate::crypto::{self, SecretKey};
use crate::error::{AlterNetError, Result};
use crate::exchange::{MAX_KNOWN, MAX_MANIFESTS, MAX_POSTS, Request, Response, expect_block};
use crate::identity::{self, Author};
use crate::library::Library;
use crate::names::{Address, MAX_TRUST_DEPTH, NameBook, Root};
use crate::network::{self, Node, RequestHandler, Status};
use crate::record::{
    Manifest, NameList, RecordKind, SignedRecord, SiteMeta, TrustList, Zone, dht_key, newest,
    normalize_tag,
};
use crate::types::{Cid, DirEntry, MAX_SITE_BLOCKS, Node as Block};
use crate::util::{create_private_dir, load_state, os_random, save_state};
use async_trait::async_trait;
use futures::{StreamExt, stream::FuturesUnordered};
use libp2p::PeerId;
use libp2p::identity::Keypair;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// Blocks requested at the same time for one site.
const PARALLEL_BLOCKS: usize = 16;
/// How long an opened site is used before looking for a newer version.
const SITE_TTL: Duration = Duration::from_secs(60);
const REANNOUNCE_EVERY: Duration = Duration::from_secs(6 * 3600);
const REFRESH_EVERY: Duration = Duration::from_secs(1800);
/// Board ids sent through an onion route, whose packets are small.
const ONION_KNOWN: usize = 300;

fn site_key(author: &Author) -> [u8; 32] {
    dht_key(&("site", author))
}

fn tag_key(tag: &str) -> [u8; 32] {
    dht_key(&("tag", tag))
}

fn board_key(board: &str) -> [u8; 32] {
    dht_key(&("board", board))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// State shared with the request handler.
struct Local {
    store: BlockStore,
    library: Mutex<Library>,
    boards: Mutex<BoardStore>,
}

#[async_trait]
impl RequestHandler for Local {
    async fn handle(&self, request: Request) -> Response {
        match request {
            // Blocks of sites that were only visited are not served: the
            // answer would reveal what the user reads.
            Request::Block(cid) if lock(&self.library).is_shared(&cid) => {
                match self.store.get(&cid).await {
                    Ok(Some(data)) => Response::Block(data),
                    _ => Response::NotFound,
                }
            }
            Request::Manifest(author) => match lock(&self.library).get_pin(&author) {
                Some(pin) => Response::Records(vec![pin.record.clone()]),
                None => Response::NotFound,
            },
            Request::Tag(tag) => {
                let mut records = lock(&self.library).tagged(&tag);
                records.truncate(MAX_MANIFESTS);
                Response::Records(records)
            }
            Request::Posts { board, known } if known.len() <= MAX_KNOWN => {
                let known: HashSet<Cid> = known.into_iter().collect();
                match lock(&self.boards).get(&board) {
                    Some(board) => Response::Posts(
                        board
                            .posts()
                            .rev()
                            .filter(|(id, _)| !known.contains(id))
                            .take(MAX_POSTS)
                            .map(|(_, post)| post.clone())
                            .collect(),
                    ),
                    None => Response::NotFound,
                }
            }
            Request::PushPosts { board, posts } if posts.len() <= MAX_POSTS => {
                match lock(&self.boards).merge(&board, posts) {
                    Ok(_) => Response::Ok,
                    Err(_) => Response::Busy,
                }
            }
            _ => Response::NotFound,
        }
    }
}

/// A site at a particular version, ready for reading.
#[derive(Debug, Clone)]
pub struct Site {
    pub author: Author,
    pub record: SignedRecord,
    pub manifest: Manifest,
}

impl Site {
    fn new(record: SignedRecord) -> Result<Self> {
        Ok(Self {
            author: record.author,
            manifest: record.payload()?,
            record,
        })
    }

    pub fn is_encrypted(&self) -> bool {
        self.manifest.meta.encryption_salt.is_some()
    }

    pub fn info(&self) -> SiteInfo {
        let meta = &self.manifest.meta;
        SiteInfo {
            address: self.author.host(),
            uri: self.author.uri(),
            title: meta.title.clone(),
            description: meta.description.clone(),
            tags: meta.tags.clone(),
            contact: meta.contact.clone(),
            encrypted: self.is_encrypted(),
            version: self.record.sequence,
            published_at: self.record.issued_at,
        }
    }
}

/// Description of a site for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteInfo {
    /// Host part of the address: 56 characters.
    pub address: String,
    pub uri: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub contact: Option<String>,
    pub encrypted: bool,
    pub version: u64,
    pub published_at: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PublishOptions {
    /// Empty: taken from the `<title>` of `index.html`.
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub contact: Option<String>,
    /// Encrypts file contents. Names and sizes stay visible.
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Published {
    pub site: SiteInfo,
    pub files: usize,
    pub bytes: u64,
    /// Whether another node has accepted the new version already.
    pub announced: bool,
}

#[derive(Debug, Clone)]
pub enum Page {
    File {
        name: String,
        media_type: &'static str,
        data: Vec<u8>,
    },
    Directory(Vec<DirEntry>),
}

/// Outcome of resolving an address typed by a person.
#[derive(Debug, Clone)]
pub struct Resolved {
    pub author: Author,
    pub path: String,
    /// Who shared the name, if it did not come from the own list.
    pub via: Option<Author>,
}

#[derive(Debug, Clone, Default)]
pub struct Overview {
    /// `None` while offline.
    pub network: Option<Status>,
    pub used: u64,
    pub quota: u64,
    pub pins: usize,
}

struct CachedSite {
    at: Instant,
    site: Site,
    providers: Vec<PeerId>,
}

struct Inner {
    config: Config,
    keypair: Keypair,
    author: Author,
    local: Arc<Local>,
    names: Mutex<NameBook>,
    grants: Mutex<BTreeMap<Author, BTreeSet<Capability>>>,
    sites: Mutex<HashMap<Author, CachedSite>>,
    keys: Mutex<HashMap<(Author, [u8; 16]), SecretKey>>,
    /// Held shared while blocks are collected for a pin, exclusively while
    /// unneeded blocks are removed.
    collecting: tokio::sync::RwLock<()>,
    publishing: tokio::sync::Mutex<()>,
    node: OnceLock<Node>,
    announce: tokio::sync::Notify,
    _lock: std::fs::File,
}

#[derive(Clone)]
pub struct Client(Arc<Inner>);

impl Client {
    /// Opens the data directory, creating it and an identity if needed.
    pub fn open(config: Config, password: Option<&str>) -> Result<Self> {
        config.validate()?;
        let dir = &config.data_dir;
        create_private_dir(dir)?;
        let guard = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("lock"))?;
        guard.try_lock().map_err(|_| {
            AlterNetError::Config(format!(
                "{} is in use by another AlterNet process",
                dir.display()
            ))
        })?;
        let keypair = identity::load_or_create(&config.identity_path(), password)?;
        let local = Local {
            store: BlockStore::open(dir.join("blocks"), config.quota_bytes()?)?,
            library: Mutex::new(Library::open(dir.join("library"))?),
            boards: Mutex::new(BoardStore::open(dir.join("boards"))?),
        };
        Ok(Self(Arc::new(Inner {
            author: Author::from_keypair(&keypair),
            keypair,
            local: Arc::new(local),
            names: Mutex::new(NameBook::open(dir.join("names"))?),
            grants: Mutex::new(load_state(&dir.join("app-permissions"))?),
            sites: Mutex::default(),
            keys: Mutex::default(),
            collecting: tokio::sync::RwLock::new(()),
            publishing: tokio::sync::Mutex::new(()),
            node: OnceLock::new(),
            announce: tokio::sync::Notify::new(),
            _lock: guard,
            config,
        })))
    }

    /// Starts the network node and the background upkeep.
    pub async fn go_online(&self) -> Result<()> {
        if self.0.node.get().is_some() {
            return Ok(());
        }
        let node =
            network::spawn(self.0.keypair.clone(), &self.0.config, self.0.local.clone()).await?;
        if self.0.node.set(node).is_ok() {
            let weak = Arc::downgrade(&self.0);
            tokio::spawn(peers_loop(weak.clone()));
            tokio::spawn(announce_loop(weak.clone()));
            tokio::spawn(refresh_loop(weak));
        }
        Ok(())
    }

    /// The network node. Fails while offline.
    pub fn node(&self) -> Result<&Node> {
        self.0
            .node
            .get()
            .ok_or_else(|| AlterNetError::Network("not connected".into()))
    }

    pub fn config(&self) -> &Config {
        &self.0.config
    }

    pub fn author(&self) -> Author {
        self.0.author
    }

    /// Protects the identity file with a password, or removes the protection.
    pub fn set_password(&self, password: Option<&str>) -> Result<()> {
        identity::save(
            &self.0.config.identity_path(),
            &self.0.keypair,
            password.filter(|p| !p.is_empty()),
        )
    }

    pub async fn overview(&self) -> Result<Overview> {
        let network = match self.0.node.get() {
            Some(node) => Some(node.status().await?),
            None => None,
        };
        Ok(Overview {
            network,
            used: self.0.local.store.used(),
            quota: self.0.local.store.quota(),
            pins: lock(&self.0.local.library).pins().count(),
        })
    }

    // --- Publishing ------------------------------------------------------

    /// Publishes a directory or file as the new version of the own site.
    pub async fn publish(&self, path: &Path, options: PublishOptions) -> Result<Published> {
        let _one_at_a_time = self.0.publishing.lock().await;
        let mut tags = Vec::new();
        for tag in options.tags.iter().filter(|t| !t.trim().is_empty()) {
            let tag = normalize_tag(tag).ok_or_else(|| {
                AlterNetError::InvalidInput(format!(
                    "`{tag}` is not a tag: use letters, digits and `-`"
                ))
            })?;
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        let (salt, key) = match options.passphrase.filter(|p| !p.is_empty()) {
            Some(passphrase) => {
                let salt = os_random();
                (Some(salt), Some(derive_key(passphrase, salt).await?))
            }
            None => (None, None),
        };
        let mut meta = SiteMeta {
            title: options.title.trim().to_string(),
            description: options.description.trim().to_string(),
            tags,
            contact: options.contact.filter(|c| !c.trim().is_empty()),
            encryption_salt: salt,
        };
        // Catches mistakes before a large directory is imported.
        Manifest {
            root: Cid([0; 32]),
            meta: meta.clone(),
        }
        .validate()?;
        // After moving the identity to a new device, continue after the last
        // version the network knows.
        if let Ok(node) = self.node()
            && let Ok(Some(record)) = node
                .latest_record(RecordKind::Manifest, &self.0.author, "")
                .await
        {
            lock(&self.0.local.library).observe(record)?;
        }

        let imported = match self.import(path, key.as_ref()).await {
            Err(AlterNetError::QuotaExceeded { .. }) => {
                self.collect_garbage().await?;
                self.import(path, key.as_ref()).await
            }
            other => other,
        };
        let (imported, blocks, _guard) = imported?;
        if meta.title.is_empty() && key.is_none() {
            meta.title = self.title_of(&imported.root).await.unwrap_or_default();
        }
        let manifest = Manifest {
            root: imported.root,
            meta,
        };
        let record = {
            let mut library = lock(&self.0.local.library);
            let sequence = library.next_sequence(&self.0.author);
            let record = SignedRecord::create(
                &self.0.keypair,
                RecordKind::Manifest,
                "",
                sequence,
                &manifest,
            )?;
            library.observe(record.clone())?;
            library.pin(record.clone(), blocks)?;
            record
        };
        if let (Some(salt), Some(key)) = (salt, key) {
            lock(&self.0.keys).insert((self.0.author, salt), key);
        }
        lock(&self.0.sites).remove(&self.0.author);
        let announced = match self.node() {
            Ok(node) => announce_site(node, &record).await?,
            Err(_) => false,
        };
        if !announced {
            self.0.announce.notify_one();
        }
        Ok(Published {
            site: Site::new(record)?.info(),
            files: imported.files,
            bytes: imported.bytes,
            announced,
        })
    }

    async fn import(
        &self,
        path: &Path,
        key: Option<&SecretKey>,
    ) -> Result<(
        content::Imported,
        Vec<Cid>,
        tokio::sync::RwLockReadGuard<'_, ()>,
    )> {
        let guard = self.0.collecting.read().await;
        let imported = content::import(&self.0.local.store, path, key).await?;
        let blocks = content::walk(&self.0.local.store, &imported.root).await?;
        Ok((imported, blocks, guard))
    }

    async fn title_of(&self, root: &Cid) -> Option<String> {
        let store = &self.0.local.store;
        let Located::File { cid, name, .. } = content::locate(store, root, "/").await.ok()? else {
            return None;
        };
        if name != "index.html" {
            return None;
        }
        let html = content::read_file(store, &cid, None, 1024 * 1024)
            .await
            .ok()?;
        html_title(&String::from_utf8_lossy(&html))
    }

    /// The own site, if something has been published.
    pub fn own_site(&self) -> Option<Site> {
        let library = lock(&self.0.local.library);
        Site::new(library.get_pin(&self.0.author)?.record.clone()).ok()
    }

    /// Announces all kept sites again. Returns whether other nodes accepted them.
    pub async fn announce_all(&self) -> Result<bool> {
        let node = self.node()?;
        let records: Vec<SignedRecord> = lock(&self.0.local.library)
            .pins()
            .map(|p| p.record.clone())
            .collect();
        let mut accepted = true;
        for record in &records {
            accepted &= announce_site(node, record).await?;
        }
        for board in self.followed_boards() {
            node.provide(board_key(&board)).await?;
        }
        for record in self.name_records()? {
            accepted &= node.put_record(record).await?;
        }
        Ok(accepted)
    }

    fn name_records(&self) -> Result<Vec<SignedRecord>> {
        let book = lock(&self.0.names);
        let sequence = book.revision();
        let mut records = Vec::new();
        if sequence == 0 {
            return Ok(records);
        }
        let keypair = &self.0.keypair;
        for (subname, target) in book.zones() {
            records.push(SignedRecord::create(
                keypair,
                RecordKind::Zone,
                subname,
                sequence,
                &Zone { target: *target },
            )?);
        }
        if book.is_shared() {
            let names = NameList(book.names().iter().map(|(n, a)| (n.clone(), *a)).collect());
            let trust = TrustList(book.trusted().to_vec());
            records.push(SignedRecord::create(
                keypair,
                RecordKind::Names,
                "",
                sequence,
                &names,
            )?);
            records.push(SignedRecord::create(
                keypair,
                RecordKind::Trust,
                "",
                sequence,
                &trust,
            )?);
        }
        Ok(records)
    }

    // --- Reading ---------------------------------------------------------

    /// Finds the newest version of a site. Falls back to what is stored here.
    pub async fn site(&self, author: Author) -> Result<Site> {
        if let Some(cached) = lock(&self.0.sites).get(&author)
            && cached.at.elapsed() < SITE_TTL
        {
            return Ok(cached.site.clone());
        }
        let known = lock(&self.0.local.library).latest(&author).cloned();
        let own = author == self.0.author;
        let (site, providers) = match self.node() {
            Ok(node) if !own || known.is_none() => self.find_site(node, author).await?,
            _ => {
                let record = known.ok_or_else(|| AlterNetError::NotFound(author.uri()))?;
                (Site::new(record)?, Vec::new())
            }
        };
        let mut sites = lock(&self.0.sites);
        if sites.len() > 256 {
            sites.retain(|_, s| s.at.elapsed() < SITE_TTL);
        }
        sites.insert(
            author,
            CachedSite {
                at: Instant::now(),
                site: site.clone(),
                providers,
            },
        );
        Ok(site)
    }

    /// Makes the next [`Client::site`] look for a newer version right away.
    pub fn expire(&self, author: &Author) {
        lock(&self.0.sites).remove(author);
    }

    async fn find_site(&self, node: &Node, author: Author) -> Result<(Site, Vec<PeerId>)> {
        let (record, providers) = tokio::join!(
            node.latest_record(RecordKind::Manifest, &author, ""),
            node.find_providers(site_key(&author)),
        );
        let pin = lock(&self.0.local.library)
            .get_pin(&author)
            .map(|p| p.record.clone());
        let known = lock(&self.0.local.library).latest(&author).cloned();
        // An error matters only if nothing is known locally.
        let (record, providers) = match (record, providers) {
            (Err(e), _) | (_, Err(e)) if known.is_none() => return Err(e),
            (record, providers) => (record.ok().flatten(), providers.unwrap_or_default()),
        };
        let record = match record {
            Some(record) => Some(record),
            None => self.manifest_from_peers(node, author, &providers).await,
        };
        let current = match (record, known) {
            (Some(record), _) => lock(&self.0.local.library).observe(record)?,
            (None, Some(known)) => known,
            (None, None) => return Err(AlterNetError::NotFound(author.uri())),
        };
        let site = Site::new(current)?;
        // Prefer a complete older copy over a new version nobody can deliver.
        if let Some(pin) = pin
            && pin != site.record
        {
            let source = self.source_with(author, providers.clone(), false);
            if source.block(&site.manifest.root).await.is_err() {
                return Ok((Site::new(pin)?, providers));
            }
        }
        Ok((site, providers))
    }

    async fn manifest_from_peers(
        &self,
        node: &Node,
        author: Author,
        providers: &[PeerId],
    ) -> Option<SignedRecord> {
        let answers = providers.iter().take(5).map(|peer| async move {
            match node.request(*peer, Request::Manifest(author)).await {
                Ok(Response::Records(records)) => records,
                _ => Vec::new(),
            }
        });
        let records = futures::future::join_all(answers).await;
        newest(
            records.into_iter().flatten().filter(|r| {
                r.author == author && r.kind == RecordKind::Manifest && r.verify().is_ok()
            }),
        )
    }

    fn source(&self, site: &Site, strict: bool) -> NetworkSource {
        let providers = lock(&self.0.sites)
            .get(&site.author)
            .map(|s| s.providers.clone())
            .unwrap_or_default();
        self.source_with(site.author, providers, strict)
    }

    fn source_with(&self, author: Author, providers: Vec<PeerId>, strict: bool) -> NetworkSource {
        NetworkSource {
            client: self.clone(),
            author,
            looked_up: tokio::sync::Mutex::new(!providers.is_empty()),
            providers: Mutex::new(providers),
            strict,
        }
    }

    /// Checks the passphrase of an encrypted site and remembers the key until
    /// the program ends.
    pub async fn unlock(&self, author: Author, passphrase: &str) -> Result<()> {
        let site = self.site(author).await?;
        let Some(salt) = site.manifest.meta.encryption_salt else {
            return Ok(());
        };
        let key = derive_key(passphrase.to_string(), salt).await?;
        let source = self.source(&site, false);
        let mut queue = VecDeque::from([site.manifest.root]);
        for _ in 0..1000 {
            let Some(cid) = queue.pop_front() else { break };
            let node = Block::decode(&source.block(&cid).await?)?;
            if let Block::Leaf(data) = &node {
                crypto::open(&key, data)?;
                break;
            }
            queue.extend(node.children());
        }
        lock(&self.0.keys).insert((author, salt), key);
        Ok(())
    }

    /// Whether the files of a site can be read: it is not encrypted, or
    /// [`Client::unlock`] succeeded.
    pub fn is_unlocked(&self, site: &Site) -> bool {
        self.key_for(site).is_ok()
    }

    pub fn is_pinned(&self, author: &Author) -> bool {
        lock(&self.0.local.library).get_pin(author).is_some()
    }

    fn key_for(&self, site: &Site) -> Result<Option<SecretKey>> {
        match site.manifest.meta.encryption_salt {
            None => Ok(None),
            Some(salt) => lock(&self.0.keys)
                .get(&(site.author, salt))
                .cloned()
                .map(Some)
                .ok_or(AlterNetError::PassphraseRequired),
        }
    }

    /// Reads one page, downloading only what it needs. Files over `limit`
    /// bytes are refused.
    pub async fn read(&self, author: Author, path: &str, limit: u64) -> Result<Page> {
        let site = self.site(author).await?;
        let source = self.source(&site, false);
        match content::locate(&source, &site.manifest.root, path).await? {
            Located::Directory { entries } => Ok(Page::Directory(entries)),
            Located::File { cid, size, name } => {
                if size > limit {
                    return Err(AlterNetError::InvalidInput(format!(
                        "{name} is larger than {} MiB; download the site to open it",
                        limit / (1024 * 1024)
                    )));
                }
                let key = self.key_for(&site)?;
                let data = content::read_file(&source, &cid, key.as_ref(), limit).await?;
                Ok(Page::File {
                    media_type: content::media_type(&name),
                    name,
                    data,
                })
            }
        }
    }

    /// Downloads a complete site into `dest`.
    pub async fn download(&self, author: Author, dest: &Path) -> Result<Site> {
        let site = self.site(author).await?;
        let key = self.key_for(&site)?;
        let source = self.source(&site, false);
        self.fetch_all(&source, site.manifest.root).await?;
        content::export(&source, &site.manifest.root, dest, key.as_ref()).await?;
        Ok(site)
    }

    /// Loads all blocks below `root`, several at a time.
    async fn fetch_all(&self, source: &NetworkSource, root: Cid) -> Result<Vec<Cid>> {
        let mut seen = HashSet::from([root]);
        let mut queue = VecDeque::from([root]);
        let mut running = FuturesUnordered::new();
        loop {
            while running.len() < PARALLEL_BLOCKS
                && let Some(cid) = queue.pop_front()
            {
                running.push(async move { source.block(&cid).await });
            }
            let Some(block) = running.next().await else {
                break;
            };
            for child in Block::decode(&block?)?.children() {
                if seen.insert(child) {
                    queue.push_back(child);
                }
            }
            if seen.len() > MAX_SITE_BLOCKS {
                return Err(AlterNetError::DagCorrupted("the site is too large".into()));
            }
        }
        Ok(seen.into_iter().collect())
    }

    // --- Keeping sites ---------------------------------------------------

    /// Downloads a site completely, keeps it and serves it to others.
    pub async fn pin(&self, author: Author) -> Result<Site> {
        let site = self.site(author).await?;
        if let Err(e) = self.pin_version(&site).await {
            let AlterNetError::QuotaExceeded { .. } = e else {
                return Err(e);
            };
            self.collect_garbage().await?;
            self.pin_version(&site).await?;
        }
        if let Ok(node) = self.node() {
            announce_site(node, &site.record).await?;
        }
        Ok(site)
    }

    async fn pin_version(&self, site: &Site) -> Result<()> {
        let _guard = self.0.collecting.read().await;
        let source = self.source(site, true);
        let blocks = self.fetch_all(&source, site.manifest.root).await?;
        lock(&self.0.local.library).pin(site.record.clone(), blocks)
    }

    /// Stops keeping a site. For the own site this ends its publication from
    /// this device; copies kept by others remain.
    pub async fn unpin(&self, author: Author) -> Result<bool> {
        let pin = lock(&self.0.local.library).get_pin(&author).cloned();
        let Some(pin) = pin else { return Ok(false) };
        lock(&self.0.local.library).unpin(&author)?;
        if let Ok(node) = self.node() {
            node.stop_providing(site_key(&author)).await?;
            for tag in pin.manifest()?.meta.tags {
                if lock(&self.0.local.library).tagged(&tag).is_empty() {
                    node.stop_providing(tag_key(&tag)).await?;
                }
            }
        }
        self.collect_garbage().await?;
        Ok(true)
    }

    pub fn pins(&self) -> Vec<(Site, usize)> {
        lock(&self.0.local.library)
            .pins()
            .filter_map(|p| Some((Site::new(p.record.clone()).ok()?, p.blocks.len())))
            .collect()
    }

    /// Removes blocks that belong to no kept site. Returns the bytes freed.
    pub async fn collect_garbage(&self) -> Result<u64> {
        let _guard = self.0.collecting.write().await;
        self.evict(u64::MAX).await
    }

    /// Caller holds `collecting` exclusively.
    async fn evict(&self, enough: u64) -> Result<u64> {
        let store = &self.0.local.store;
        let mut freed = 0;
        for cid in store.cids() {
            if freed >= enough {
                break;
            }
            if !lock(&self.0.local.library).is_shared(&cid) {
                freed += store.remove(&cid).await?;
            }
        }
        Ok(freed)
    }

    /// Removes cached pages and the list of visited sites.
    pub async fn clear_history(&self) -> Result<u64> {
        lock(&self.0.local.library).forget_visited(&self.0.author)?;
        lock(&self.0.sites).clear();
        lock(&self.0.keys).clear();
        self.collect_garbage().await
    }

    // --- Names -----------------------------------------------------------

    pub fn with_names<T>(&self, f: impl FnOnce(&NameBook) -> T) -> T {
        f(&lock(&self.0.names))
    }

    /// Changes names, trust or subnames, then publishes what is shared.
    pub fn edit_names<T>(&self, f: impl FnOnce(&mut NameBook) -> Result<T>) -> Result<T> {
        let result = f(&mut lock(&self.0.names))?;
        self.0.announce.notify_one();
        Ok(result)
    }

    /// Resolves an address as typed: a key, a petname, or subnames of either.
    pub async fn resolve(&self, address: &str) -> Result<Resolved> {
        let address = Address::parse(address)?;
        let (mut author, via) = match &address.root {
            Root::Key(author) => (*author, None),
            Root::Petname(name) => self.resolve_petname(name).await?,
        };
        for subname in &address.subnames {
            let own = (author == self.0.author)
                .then(|| lock(&self.0.names).zones().get(subname).copied())
                .flatten();
            let target = match own {
                Some(target) => target,
                None => self
                    .node()?
                    .latest_record(RecordKind::Zone, &author, subname)
                    .await?
                    .map(|r| r.payload::<Zone>())
                    .transpose()?
                    .and_then(|z| z.target),
            };
            author = target.ok_or_else(|| AlterNetError::UnknownName(subname.clone()))?;
        }
        Ok(Resolved {
            author,
            path: address.path,
            via,
        })
    }

    async fn resolve_petname(&self, name: &str) -> Result<(Author, Option<Author>)> {
        let unknown = || AlterNetError::UnknownName(name.to_string());
        if name == "me" {
            return Ok((self.0.author, None));
        }
        let mut level: Vec<Author> = {
            let book = lock(&self.0.names);
            if let Some(author) = book.names().get(name) {
                return Ok((*author, None));
            }
            book.trusted().to_vec()
        };
        if level.is_empty() {
            return Err(unknown());
        }
        let node = self.node()?;
        let mut visited = HashSet::from([self.0.author]);
        for depth in 0..MAX_TRUST_DEPTH {
            level.retain(|a| visited.insert(*a));
            level.truncate(64);
            let lists = level.iter().map(|author| async move {
                let record = node.latest_record(RecordKind::Names, author, "").await;
                let names = record.ok().flatten()?.payload::<NameList>().ok()?;
                names.get(name).map(|target| (target, *author))
            });
            let found: Vec<(Author, Author)> = futures::future::join_all(lists)
                .await
                .into_iter()
                .flatten()
                .collect();
            if let Some((target, via)) = found.first() {
                // Picking one side silently would let any trusted person
                // redirect a name somebody else already explains differently.
                if found.iter().any(|(t, _)| t != target) {
                    return Err(AlterNetError::InvalidInput(format!(
                        "people you trust disagree about `{name}`; open the full address \
                         and save a name of your own"
                    )));
                }
                return Ok((*target, Some(*via)));
            }
            if depth + 1 < MAX_TRUST_DEPTH {
                let lists = level.iter().map(|author| async move {
                    let record = node.latest_record(RecordKind::Trust, author, "").await;
                    record.ok().flatten()?.payload::<TrustList>().ok()
                });
                level = futures::future::join_all(lists)
                    .await
                    .into_iter()
                    .flatten()
                    .flat_map(|list| list.0)
                    .collect();
            }
        }
        Err(unknown())
    }

    // --- Discovery -------------------------------------------------------

    /// Sites published under a tag, newest first.
    pub async fn search(&self, tag: &str) -> Result<Vec<SiteInfo>> {
        let tag = normalize_tag(tag).ok_or_else(|| {
            AlterNetError::InvalidInput("a tag consists of letters, digits and `-`".into())
        })?;
        let node = self.node()?;
        let providers = node.find_providers(tag_key(&tag)).await?;
        let answers = providers.into_iter().map(|peer| {
            let tag = tag.clone();
            async move {
                match node.request(peer, Request::Tag(tag)).await {
                    Ok(Response::Records(mut records)) => {
                        records.truncate(MAX_MANIFESTS);
                        records
                    }
                    _ => Vec::new(),
                }
            }
        });
        let answers = futures::future::join_all(answers).await;
        let mut sites: HashMap<Author, SignedRecord> = HashMap::new();
        let own = lock(&self.0.local.library).tagged(&tag);
        for record in answers.into_iter().flatten().chain(own) {
            if record.kind != RecordKind::Manifest || record.verify().is_err() {
                continue;
            }
            match sites.get(&record.author) {
                Some(known) if !record.supersedes(known) => {}
                _ => {
                    sites.insert(record.author, record);
                }
            }
        }
        let mut infos: Vec<SiteInfo> = sites
            .into_values()
            .filter_map(|r| Site::new(r).ok())
            .map(|s| s.info())
            .filter(|i| i.tags.contains(&tag))
            .collect();
        infos.sort_by(|a, b| b.published_at.cmp(&a.published_at).then(a.uri.cmp(&b.uri)));
        Ok(infos)
    }

    // --- Boards ----------------------------------------------------------

    pub fn followed_boards(&self) -> Vec<String> {
        lock(&self.0.local.boards).followed()
    }

    /// Keeps a board on this device and serves it to others.
    pub async fn follow_board(&self, name: &str) -> Result<()> {
        lock(&self.0.local.boards).follow(name)?;
        if let Ok(node) = self.node() {
            node.provide(board_key(name)).await?;
        }
        Ok(())
    }

    pub async fn unfollow_board(&self, name: &str) -> Result<bool> {
        let removed = lock(&self.0.local.boards).unfollow(name)?;
        if removed && let Ok(node) = self.node() {
            node.stop_providing(board_key(name)).await?;
        }
        Ok(removed)
    }

    pub fn hide_author(&self, author: Author, hidden: bool) -> Result<()> {
        lock(&self.0.local.boards).hide(author, hidden)
    }

    /// Posts of a board, after asking other nodes for new ones. Boards that are
    /// not followed are only shown, not stored.
    pub async fn board(&self, name: &str) -> Result<Board> {
        if !crate::record::is_valid_name(name) {
            return Err(AlterNetError::InvalidInput(
                "board names are 1-40 characters: a-z, 0-9, `-` and `_`".into(),
            ));
        }
        let (stored, hidden) = {
            let boards = lock(&self.0.local.boards);
            let hidden: HashSet<Author> = boards.hidden().copied().collect();
            (boards.get(name).cloned(), hidden)
        };
        let followed = stored.is_some();
        let mut board = stored.unwrap_or_default();
        let Ok(node) = self.node() else {
            return Ok(board);
        };
        let max_known = match node.privacy() {
            Privacy::Onion => ONION_KNOWN,
            _ => MAX_KNOWN,
        };
        let mut fresh = Vec::new();
        for peer in node
            .find_providers(board_key(name))
            .await?
            .into_iter()
            .take(4)
        {
            for _ in 0..crate::board::MAX_POSTS / MAX_POSTS {
                let known = board
                    .posts()
                    .rev()
                    .map(|(id, _)| *id)
                    .take(max_known)
                    .collect();
                let request = Request::Posts {
                    board: name.to_string(),
                    known,
                };
                let Ok(Response::Posts(mut posts)) = node.request(peer, request).await else {
                    break;
                };
                posts.truncate(MAX_POSTS);
                let mut added = false;
                for post in posts {
                    if post.board == name
                        && !hidden.contains(&post.author)
                        && board.insert(post.clone()).unwrap_or(false)
                    {
                        added = true;
                        fresh.push(post);
                    }
                }
                if !added {
                    break;
                }
            }
        }
        if followed && !fresh.is_empty() {
            lock(&self.0.local.boards).merge(name, fresh)?;
        }
        Ok(board)
    }

    /// Writes to a board, which is followed from then on. Returns the id of the
    /// post and how many other nodes have received it.
    pub async fn post(
        &self,
        board: &str,
        parent: Option<Cid>,
        title: &str,
        body: &str,
    ) -> Result<(Cid, usize)> {
        let post = {
            let (keypair, board) = (self.0.keypair.clone(), board.to_string());
            let (title, body) = (title.to_string(), body.to_string());
            tokio::task::spawn_blocking(move || {
                Post::create(&keypair, &board, parent, &title, &body)
            })
            .await
            .map_err(|e| AlterNetError::Io(std::io::Error::other(e)))??
        };
        let id = post.id()?;
        lock(&self.0.local.boards).follow(board)?;
        lock(&self.0.local.boards).merge(board, vec![post.clone()])?;
        let Ok(node) = self.node() else {
            return Ok((id, 0));
        };
        let providers = node.find_providers(board_key(board)).await?;
        let pushes = providers.into_iter().map(|peer| {
            let request = Request::PushPosts {
                board: board.to_string(),
                posts: vec![post.clone()],
            };
            async move { matches!(node.request(peer, request).await, Ok(Response::Ok)) }
        });
        let received = futures::future::join_all(pushes).await;
        node.provide(board_key(board)).await?;
        Ok((id, received.into_iter().filter(|ok| *ok).count()))
    }

    // --- Apps ------------------------------------------------------------

    /// Reads the description of an app.
    pub async fn app(&self, author: Author) -> Result<AppManifest> {
        let json = self
            .read_bytes(author, apps::MANIFEST_FILE, 64 * 1024)
            .await?;
        Ok(AppManifest::parse(&json)?)
    }

    pub fn app_permissions(&self, author: &Author) -> BTreeSet<Capability> {
        lock(&self.0.grants)
            .get(author)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_app_permissions(
        &self,
        author: Author,
        capabilities: impl IntoIterator<Item = Capability>,
    ) -> Result<()> {
        let mut grants = lock(&self.0.grants);
        grants.insert(author, capabilities.into_iter().collect());
        save_state(&self.0.config.data_dir.join("app-permissions"), &*grants)
    }

    /// Runs an app with the permissions granted before.
    pub async fn run_app(&self, author: Author, input: Vec<u8>) -> Result<RunOutput> {
        let manifest = self.app(author).await?;
        let limits = apps::Limits::default();
        let wasm = self
            .read_bytes(author, apps::WASM_FILE, limits.wasm_bytes as u64)
            .await?;
        let dir = self.0.config.data_dir.join("app-storage");
        create_private_dir(&dir)?;
        let storage_path = dir.join(author.host());
        let storage: AppStorage = load_state(&storage_path)?;
        let run = RunInput {
            granted: self.app_permissions(&author).into_iter().collect(),
            input,
            storage,
            pages: Box::new(AppPages {
                client: self.clone(),
                author,
                runtime: tokio::runtime::Handle::current(),
            }),
            limits,
        };
        let output = tokio::task::spawn_blocking(move || apps::run(&manifest, &wasm, run))
            .await
            .map_err(|e| AlterNetError::Io(std::io::Error::other(e)))??;
        if let Some(storage) = &output.storage {
            save_state(&storage_path, storage)?;
        }
        Ok(output)
    }

    async fn read_bytes(&self, author: Author, path: &str, limit: u64) -> Result<Vec<u8>> {
        match self.read(author, path, limit).await? {
            Page::File { data, .. } => Ok(data),
            Page::Directory(_) => Err(AlterNetError::NotFound(format!("/{path}"))),
        }
    }
}

struct AppPages {
    client: Client,
    author: Author,
    runtime: tokio::runtime::Handle,
}

impl PageReader for AppPages {
    fn own(&mut self, path: &str) -> Option<Vec<u8>> {
        self.runtime
            .block_on(self.client.read_bytes(self.author, path, apps::MAX_READ))
            .ok()
    }

    fn other(&mut self, uri: &str) -> Option<Vec<u8>> {
        self.runtime.block_on(async {
            let target = self.client.resolve(uri).await.ok()?;
            // Pages unlocked by the user are not handed to other sites' code.
            if target.author != self.author
                && self.client.site(target.author).await.ok()?.is_encrypted()
            {
                return None;
            }
            self.client
                .read_bytes(target.author, &target.path, apps::MAX_READ)
                .await
                .ok()
        })
    }
}

/// Reads blocks from the local store and, if missing, from the site's providers.
struct NetworkSource {
    client: Client,
    author: Author,
    providers: Mutex<Vec<PeerId>>,
    looked_up: tokio::sync::Mutex<bool>,
    /// Whether a block that cannot be stored is an error.
    strict: bool,
}

impl NetworkSource {
    async fn fetch(&self, cid: &Cid) -> Result<Vec<u8>> {
        let missing = || AlterNetError::BlockNotFound(cid.to_string());
        let Ok(node) = self.client.node() else {
            return Err(missing());
        };
        if let Some(data) = self.ask_providers(node, cid).await {
            return Ok(data);
        }
        {
            let mut looked_up = self.looked_up.lock().await;
            if !*looked_up {
                *looked_up = true;
                let found = node.find_providers(site_key(&self.author)).await?;
                *lock(&self.providers) = found;
            }
        }
        self.ask_providers(node, cid).await.ok_or_else(missing)
    }

    async fn ask_providers(&self, node: &Node, cid: &Cid) -> Option<Vec<u8>> {
        let providers = lock(&self.providers).clone();
        for peer in providers {
            let result = match node.request(peer, Request::Block(*cid)).await {
                Ok(response) => expect_block(cid, response),
                Err(e) => Err(e),
            };
            match result {
                Ok(data) => return Some(data),
                Err(e) => {
                    tracing::debug!("{peer} did not deliver {cid}: {e}");
                    // Ask it last from now on.
                    let mut providers = lock(&self.providers);
                    if let Some(i) = providers.iter().position(|p| *p == peer) {
                        let peer = providers.remove(i);
                        providers.push(peer);
                    }
                }
            }
        }
        None
    }

    async fn keep(&self, data: Vec<u8>) -> Result<()> {
        let store = &self.client.0.local.store;
        match store.put(data.clone()).await {
            Err(AlterNetError::QuotaExceeded { .. }) if !self.strict => {
                // Make room for a quarter of the quota at once, so this stays rare.
                if let Ok(_guard) = self.client.0.collecting.try_write() {
                    self.client.evict(store.quota() / 4).await?;
                    let _ = store.put(data).await;
                }
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }
}

#[async_trait]
impl BlockSource for NetworkSource {
    async fn block(&self, cid: &Cid) -> Result<Vec<u8>> {
        if let Some(data) = self.client.0.local.store.get(cid).await? {
            return Ok(data);
        }
        let data = self.fetch(cid).await?;
        self.keep(data.clone()).await?;
        Ok(data)
    }
}

async fn announce_site(node: &Node, record: &SignedRecord) -> Result<bool> {
    node.provide(site_key(&record.author)).await?;
    for tag in record.payload::<Manifest>()?.meta.tags {
        node.provide(tag_key(&tag)).await?;
    }
    node.put_record(record.clone()).await
}

async fn derive_key(passphrase: String, salt: [u8; 16]) -> Result<SecretKey> {
    tokio::task::spawn_blocking(move || crypto::derive_password_key(&passphrase, &salt))
        .await
        .map_err(|e| AlterNetError::Io(std::io::Error::other(e)))?
}

fn html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let start = start + lower[start..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    let title = html[start..end]
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let mut title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    while title.len() > 200 {
        title.pop();
    }
    (!title.is_empty()).then_some(title)
}

type Weak = std::sync::Weak<Inner>;

/// Keeps records and provider entries alive: soon after a change, when this
/// node gets a new address, and every few hours.
async fn announce_loop(weak: Weak) {
    let mut retry = Duration::from_secs(1);
    let mut wait = Duration::ZERO;
    let Some(mut addresses) = weak
        .upgrade()
        .and_then(|i| i.node.get().map(Node::address_changes))
    else {
        return;
    };
    loop {
        let changed = async {
            // The strong reference must not outlive the wait.
            loop {
                let Some(inner) = weak.upgrade() else { return };
                let notified =
                    tokio::time::timeout(Duration::from_secs(5), inner.announce.notified()).await;
                if notified.is_ok() {
                    return;
                }
            }
        };
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            () = changed => {}
            result = addresses.changed() => {
                if result.is_err() {
                    return;
                }
                // Several addresses are usually found together.
                tokio::time::sleep(Duration::from_secs(3)).await;
                addresses.mark_unchanged();
            }
        }
        let Some(inner) = weak.upgrade() else { return };
        let client = Client(inner);
        let connected = client.node().cloned();
        let connected = match connected {
            Ok(node) => node.wait_connected(Duration::ZERO).await.unwrap_or(false),
            Err(_) => return,
        };
        if connected && client.announce_all().await.unwrap_or(false) {
            wait = REANNOUNCE_EVERY;
            retry = Duration::from_secs(1);
        } else {
            wait = retry;
            retry = (retry * 2).min(Duration::from_secs(300));
        }
    }
}

/// Reconnects to the nodes known from last time and remembers the current ones.
async fn peers_loop(weak: Weak) {
    const MAX_REMEMBERED: usize = 32;
    let Some((node, path)) = weak.upgrade().and_then(|inner| {
        let path = inner.config.data_dir.join("peers");
        Some((inner.node.get()?.clone(), path))
    }) else {
        return;
    };
    let known: Vec<String> = load_state(&path).unwrap_or_default();
    for addr in known
        .iter()
        .take(MAX_REMEMBERED)
        .filter_map(|a| a.parse().ok())
    {
        let node = node.clone();
        tokio::spawn(async move { node.dial(addr).await });
    }
    drop(node);
    loop {
        tokio::time::sleep(Duration::from_secs(120)).await;
        let Some(inner) = weak.upgrade() else { return };
        let Ok(status) = Client(inner).overview().await else {
            return;
        };
        let current: Vec<String> = status
            .network
            .into_iter()
            .flat_map(|s| s.dialable)
            .take(MAX_REMEMBERED)
            .map(|a| a.to_string())
            .collect();
        // Being offline for a while must not erase what is known.
        if !current.is_empty()
            && let Err(e) = save_state(&path, &current)
        {
            tracing::warn!("could not save known nodes: {e}");
        }
    }
}

/// Fetches new versions of kept sites and new posts of followed boards.
async fn refresh_loop(weak: Weak) {
    let mut wait = Duration::from_secs(20);
    loop {
        tokio::time::sleep(wait).await;
        wait = REFRESH_EVERY;
        let Some(inner) = weak.upgrade() else { return };
        let client = Client(inner);
        for (site, _) in client.pins() {
            if site.author == client.author() {
                continue;
            }
            match client.site(site.author).await {
                Ok(newer) if newer.record.supersedes(&site.record) => {
                    match client.pin(site.author).await {
                        Ok(site) => tracing::info!("updated {}", site.author.uri()),
                        Err(e) => tracing::warn!("could not update {}: {e}", site.author.uri()),
                    }
                }
                _ => {}
            }
        }
        for board in client.followed_boards() {
            if let Err(e) = client.board(&board).await {
                tracing::debug!("could not update board {board}: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(
            html_title("<HTML><Title lang=en>\n A &amp; B </title>").as_deref(),
            Some("A & B")
        );
        assert_eq!(html_title("<title></title>"), None);
        assert_eq!(html_title("<title>İstanbul"), None);
        assert_eq!(html_title("İİ<title>ığ</title>").as_deref(), Some("ığ"));
    }
}
