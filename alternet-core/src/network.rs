//! The peer-to-peer node: transports, DHT, direct requests and relaying.
//!
//! [`spawn`] starts the swarm in a background task and returns a [`Node`]
//! handle. The task stops when the last handle is dropped.

use crate::config::{Config, Privacy};
use crate::crypto::{SecretKey, x25519_public};
use crate::error::{AlterNetError, Result};
use crate::exchange::{
    EXCHANGE_PROTOCOL, ExitRequest, ExitResponse, MAX_REQUEST_SIZE, MAX_RESPONSE_SIZE, Request,
    Response, Wire, cover_request,
};
use crate::identity::{self, Author};
use crate::onion::{self, OnionPacket, Peeled, Relay};
use crate::record::{RecordKind, RelayKey, SignedRecord, dht_key, newest};
use crate::socks5::{Socks5Config, Socks5Transport};
use crate::util::random_below;
use async_trait::async_trait;
use futures::{FutureExt, StreamExt};
use libp2p::core::muxing::StreamMuxerBox;
use libp2p::core::transport::{Boxed, ListenerId, OrTransport};
use libp2p::core::upgrade::Version;
use libp2p::core::{ConnectedPoint, Transport};
use libp2p::identity::Keypair;
use libp2p::kad::store::RecordStore;
use libp2p::multiaddr::Protocol;
use libp2p::swarm::behaviour::toggle::Toggle;
use libp2p::swarm::dial_opts::{DialOpts, PeerCondition};
use libp2p::swarm::{NetworkBehaviour, SwarmEvent};
use libp2p::{
    Multiaddr, PeerId, StreamProtocol, Swarm, dcutr, dns, identify, kad, mdns, noise, quic, relay,
    request_response as rr, tcp, upnp, yamux,
};
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot, watch};

const KAD_PROTOCOL: &str = "/alternet/kad/2.0.0";
const IDENTIFY_PROTOCOL: &str = "/alternet/2.0.0";
/// Every version of this program introduces itself with this prefix.
const IDENTIFY_PREFIX: &str = "/alternet/";
/// Upper bound for the list of peers known to run another program.
const MAX_FOREIGN: usize = 1024;
const QUERY_TIMEOUT: Duration = Duration::from_secs(20);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Slower networks need more patience.
const TOR_FACTOR: u32 = 4;
/// Requests served at the same time, in total and per peer.
const MAX_SERVING: usize = 128;
const MAX_SERVING_PER_PEER: usize = 16;
/// A lookup stops once it has this many results.
const ENOUGH_PROVIDERS: usize = 16;
const ENOUGH_RECORDS: usize = 5;
/// Relays a node behind a router keeps a reservation with.
const MAX_RESERVATIONS: usize = 2;
const RELAY_CACHE_TTL: Duration = Duration::from_secs(10 * 60);

/// Label of the provider list naming all nodes that relay onion packets.
fn relays_key() -> [u8; 32] {
    dht_key(&"onion relays")
}

/// Answers requests from other nodes.
#[async_trait]
pub trait RequestHandler: Send + Sync + 'static {
    async fn handle(&self, request: Request) -> Response;
}

#[derive(NetworkBehaviour)]
struct Behaviour {
    // First, so that refused connections never reach the others.
    limits: libp2p_connection_limits::Behaviour,
    kad: kad::Behaviour<kad::store::MemoryStore>,
    identify: identify::Behaviour,
    exchange: rr::cbor::Behaviour<Wire, Wire>,
    relay_client: relay::client::Behaviour,
    relay_server: Toggle<relay::Behaviour>,
    dcutr: Toggle<dcutr::Behaviour>,
    mdns: Toggle<mdns::tokio::Behaviour>,
    upnp: Toggle<upnp::tokio::Behaviour>,
}

type Reply<T> = oneshot::Sender<Result<T>>;

enum Command {
    Listen(Multiaddr, Reply<Multiaddr>),
    Dial(DialOpts, Reply<PeerId>),
    PutRecord(Box<SignedRecord>, Reply<bool>),
    GetRecords([u8; 32], Reply<Vec<SignedRecord>>),
    Provide([u8; 32], Reply<()>),
    StopProviding([u8; 32]),
    FindProviders([u8; 32], Reply<Vec<PeerId>>),
    FindPeer(PeerId, Reply<Vec<Multiaddr>>),
    Send(PeerId, Wire, Reply<Wire>),
    Answer(PeerId, rr::ResponseChannel<Wire>, Wire),
    Status(oneshot::Sender<Status>),
}

/// Snapshot of the node's connectivity.
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub peers: Vec<(PeerId, Multiaddr)>,
    pub listening: Vec<Multiaddr>,
    /// Addresses under which others can reach this node.
    pub external: Vec<Multiaddr>,
    /// Addresses of current peers that can be dialed again later.
    pub dialable: Vec<Multiaddr>,
    pub dht_server: bool,
}

struct Shared {
    commands: mpsc::Sender<Command>,
    peer_id: PeerId,
    privacy: Privacy,
    onion_hops: usize,
    relay_cache: tokio::sync::Mutex<Option<(Instant, Vec<Relay>)>>,
    changes: watch::Receiver<u64>,
}

/// Handle to a running node. Cheap to clone.
#[derive(Clone)]
pub struct Node(Arc<Shared>);

impl Node {
    pub fn peer_id(&self) -> PeerId {
        self.0.peer_id
    }

    pub fn privacy(&self) -> Privacy {
        self.0.privacy
    }

    /// Changes whenever this node becomes reachable under other addresses.
    pub fn address_changes(&self) -> watch::Receiver<u64> {
        self.0.changes.clone()
    }

    async fn send(&self, command: Command) -> Result<()> {
        self.0.commands.send(command).await.map_err(|_| stopped())
    }

    async fn ask<T>(&self, make: impl FnOnce(Reply<T>) -> Command) -> Result<T> {
        let (tx, rx) = oneshot::channel();
        self.send(make(tx)).await?;
        rx.await.map_err(|_| stopped())?
    }

    /// Starts listening and returns the first bound address.
    pub async fn listen(&self, addr: Multiaddr) -> Result<Multiaddr> {
        self.ask(|tx| Command::Listen(addr, tx)).await
    }

    /// Connects to an address and returns the id of the node found there.
    pub async fn dial(&self, addr: Multiaddr) -> Result<PeerId> {
        self.ask(|tx| Command::Dial(addr.into(), tx)).await
    }

    pub async fn status(&self) -> Result<Status> {
        let (tx, rx) = oneshot::channel();
        self.send(Command::Status(tx)).await?;
        rx.await.map_err(|_| stopped())
    }

    /// Waits until at least one peer is connected.
    pub async fn wait_connected(&self, timeout: Duration) -> Result<bool> {
        let deadline = Instant::now() + timeout;
        loop {
            let status = self.status().await?;
            if status.peers.iter().any(|(p, _)| *p != self.peer_id()) {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Stores a record in the DHT. Returns whether another node accepted it; if
    /// not, it is only kept here until peers are found.
    pub async fn put_record(&self, record: SignedRecord) -> Result<bool> {
        self.ask(|tx| Command::PutRecord(Box::new(record), tx))
            .await
    }

    /// Announces that this node offers what `key` stands for.
    pub async fn provide(&self, key: [u8; 32]) -> Result<()> {
        self.ask(|tx| Command::Provide(key, tx)).await
    }

    pub async fn stop_providing(&self, key: [u8; 32]) -> Result<()> {
        self.send(Command::StopProviding(key)).await
    }

    /// Valid records stored under `key`, honouring the privacy level.
    pub async fn get_records(&self, key: [u8; 32]) -> Result<Vec<SignedRecord>> {
        if self.0.privacy != Privacy::Onion {
            return self.get_records_direct(key).await;
        }
        match self.through_onion(ExitRequest::GetRecords(key)).await? {
            // The exit relay is not trusted, so everything is checked again here.
            ExitResponse::Records(records) => Ok(records
                .into_iter()
                .filter(|r| r.key() == key && r.verify().is_ok())
                .collect()),
            _ => Err(AlterNetError::Network(
                "the relay could not look this up".into(),
            )),
        }
    }

    async fn get_records_direct(&self, key: [u8; 32]) -> Result<Vec<SignedRecord>> {
        self.ask(|tx| Command::GetRecords(key, tx)).await
    }

    /// Newest valid record of a kind, or `None`.
    pub async fn latest_record(
        &self,
        kind: RecordKind,
        author: &Author,
        topic: &str,
    ) -> Result<Option<SignedRecord>> {
        let key = SignedRecord::key_for(kind, author, topic);
        Ok(newest(self.get_records(key).await?))
    }

    /// Nodes that announced `key`, honouring the privacy level. Never contains
    /// this node.
    pub async fn find_providers(&self, key: [u8; 32]) -> Result<Vec<PeerId>> {
        if self.0.privacy != Privacy::Onion {
            return self.find_providers_direct(key).await;
        }
        match self.through_onion(ExitRequest::FindProviders(key)).await? {
            ExitResponse::Providers(peers) => Ok(peers
                .iter()
                .take(ENOUGH_PROVIDERS)
                .filter_map(|p| PeerId::from_bytes(p).ok())
                .filter(|p| *p != self.peer_id())
                .collect()),
            _ => Err(AlterNetError::Network(
                "the relay could not look this up".into(),
            )),
        }
    }

    async fn find_providers_direct(&self, key: [u8; 32]) -> Result<Vec<PeerId>> {
        let mut providers = self.ask(|tx| Command::FindProviders(key, tx)).await?;
        providers.retain(|p| *p != self.peer_id());
        providers.shuffle(&mut rand::rng());
        Ok(providers)
    }

    /// Sends a request to `peer`, honouring the privacy level.
    pub async fn request(&self, peer: PeerId, request: Request) -> Result<Response> {
        match self.0.privacy {
            Privacy::Clear | Privacy::Tor => self.request_direct(peer, &request).await,
            Privacy::Padded => {
                tokio::time::sleep(Duration::from_millis(random_below(50))).await;
                self.request_direct(peer, &request).await
            }
            Privacy::Onion => {
                match self
                    .through_onion(ExitRequest::exchange(&peer, request))
                    .await?
                {
                    ExitResponse::Exchange(response) => Ok(response),
                    _ => Err(AlterNetError::Network(
                        "the relay could not reach the peer".into(),
                    )),
                }
            }
        }
    }

    async fn request_direct(&self, peer: PeerId, request: &Request) -> Result<Response> {
        let wire = Wire::pack(request)?;
        let answer = match self.ask(|tx| Command::Send(peer, wire.clone(), tx)).await {
            Ok(answer) => answer,
            // The peer may have moved: look up its current addresses once.
            Err(first) => {
                if !self.reconnect(peer).await {
                    return Err(first);
                }
                self.ask(|tx| Command::Send(peer, wire, tx)).await?
            }
        };
        answer.unpack()
    }

    async fn reconnect(&self, peer: PeerId) -> bool {
        let Ok(addresses) = self.ask(|tx| Command::FindPeer(peer, tx)).await else {
            return false;
        };
        if addresses.is_empty() {
            return false;
        }
        let opts = DialOpts::peer_id(peer)
            .condition(PeerCondition::Disconnected)
            .addresses(addresses)
            .build();
        self.ask(|tx| Command::Dial(opts, tx)).await.is_ok()
    }

    /// Relays currently announced, without this node.
    pub async fn relays(&self) -> Result<Vec<Relay>> {
        let mut cache = self.0.relay_cache.lock().await;
        if let Some((at, relays)) = &*cache
            && at.elapsed() < RELAY_CACHE_TTL
            && relays.len() >= self.0.onion_hops
        {
            return Ok(relays.clone());
        }
        let candidates = self.find_providers_direct(relays_key()).await?;
        let lookups = candidates.into_iter().map(|peer| async move {
            let author = Author::from_peer_id(&peer)?;
            let key = SignedRecord::key_for(RecordKind::RelayKey, &author, "");
            let record = newest(self.get_records_direct(key).await.ok()?)?;
            let key = record.payload::<RelayKey>().ok()?.x25519;
            Some(Relay { peer, key })
        });
        let relays: Vec<Relay> = futures::future::join_all(lookups)
            .await
            .into_iter()
            .flatten()
            .collect();
        *cache = Some((Instant::now(), relays.clone()));
        Ok(relays)
    }

    async fn through_onion(&self, request: ExitRequest) -> Result<ExitResponse> {
        let hops = self.0.onion_hops;
        let mut last = None;
        for _ in 0..3 {
            let mut relays = self.relays().await?;
            // The target must not also be a relay on the route.
            if let ExitRequest::Exchange { peer, .. } = &request {
                relays.retain(|r| r.peer.to_bytes() != *peer);
            }
            if relays.len() < hops {
                return Err(AlterNetError::Network(format!(
                    "onion mode needs {hops} relays but only {} are reachable; \
                     nothing was sent directly",
                    relays.len()
                )));
            }
            relays.shuffle(&mut rand::rng());
            relays.truncate(hops);
            let (packet, keys) = onion::wrap(&relays, request.clone())?;
            match self
                .request_direct(relays[0].peer, &Request::Onion(packet))
                .await
            {
                Ok(Response::Onion(reply)) => match onion::open_reply(&keys, &reply) {
                    Ok(answer) => return Ok(answer),
                    Err(e) => last = Some(e),
                },
                Ok(_) => {
                    last = Some(AlterNetError::Network(
                        "a relay on the route refused".into(),
                    ));
                }
                Err(e) => last = Some(e),
            }
            // Drop the entry relay, it may be gone.
            if let Some((_, cached)) = &mut *self.0.relay_cache.lock().await {
                cached.retain(|r| r.peer != relays[0].peer);
            }
        }
        Err(last.unwrap_or_else(|| AlterNetError::Network("onion route failed".into())))
    }

    /// Handles one layer of an onion packet on behalf of somebody else.
    async fn relay_onion(&self, secret: &SecretKey, packet: OnionPacket) -> Result<Response> {
        let (peeled, reply_key) = onion::peel(secret, &packet)?;
        let reply = match peeled {
            Peeled::Forward { peer, packet } => {
                match self.request_direct(peer, &Request::Onion(packet)).await? {
                    Response::Onion(reply) => onion::seal_reply(&reply_key, &reply)?,
                    other => return Ok(other),
                }
            }
            Peeled::Exit(request) => {
                let answer = self.exit(request).await.unwrap_or(ExitResponse::Failed);
                onion::seal_answer(&reply_key, &answer)?
            }
        };
        Ok(Response::Onion(reply))
    }

    async fn exit(&self, request: ExitRequest) -> Result<ExitResponse> {
        Ok(match request {
            ExitRequest::Exchange { peer, request } => {
                let peer = PeerId::from_bytes(&peer)
                    .map_err(|_| AlterNetError::Decode("invalid peer id".into()))?;
                if matches!(*request, Request::Onion(_)) || peer == self.peer_id() {
                    return Err(AlterNetError::Network("refused".into()));
                }
                ExitResponse::Exchange(self.request_direct(peer, &request).await?)
            }
            ExitRequest::GetRecords(key) => {
                ExitResponse::Records(self.get_records_direct(key).await?)
            }
            ExitRequest::FindProviders(key) => ExitResponse::Providers(
                self.find_providers_direct(key)
                    .await?
                    .into_iter()
                    .map(|p| p.to_bytes().into())
                    .collect(),
            ),
        })
    }
}

fn stopped() -> AlterNetError {
    AlterNetError::Network("the node has stopped".into())
}

fn net_err(e: impl std::fmt::Display) -> AlterNetError {
    AlterNetError::Network(e.to_string())
}

// ---------------------------------------------------------------------------
// Starting the node
// ---------------------------------------------------------------------------

type BoxedTransport = Boxed<(PeerId, StreamMuxerBox)>;

fn secure<T>(transport: T, keypair: &Keypair) -> Result<BoxedTransport>
where
    T: Transport + Send + Unpin + 'static,
    T::Output: futures::AsyncRead + futures::AsyncWrite + Send + Unpin + 'static,
    T::Error: Send + Sync + 'static,
    T::Dial: Send + 'static,
    T::ListenerUpgrade: Send + 'static,
{
    Ok(transport
        .upgrade(Version::V1Lazy)
        .authenticate(noise::Config::new(keypair).map_err(net_err)?)
        .multiplex(yamux::Config::default())
        .timeout(Duration::from_secs(60))
        .boxed())
}

fn either(a: BoxedTransport, b: BoxedTransport) -> BoxedTransport {
    OrTransport::new(a, b)
        .map(|either, _| either.into_inner())
        .boxed()
}

/// Transport for the configured privacy level. In Tor mode the result can
/// only dial through Tor; if Tor is unavailable this fails instead of falling back.
async fn base_transport(keypair: &Keypair, config: &Config) -> Result<BoxedTransport> {
    if config.privacy == Privacy::Tor {
        let proxy = config.tor_proxy.trim();
        if !proxy.is_empty() {
            let socks = Socks5Config::socks5_from_setting(Some(proxy)).map_err(net_err)?;
            crate::socks5::probe_proxy(&socks, Duration::from_secs(10))
                .await
                .map_err(|e| net_err(format!("{e}; refusing to connect without Tor")))?;
            return secure(Socks5Transport::new(socks), keypair);
        }
        return embedded_tor(keypair, config);
    }
    let tcp = secure(
        tcp::tokio::Transport::new(tcp::Config::default().nodelay(true)),
        keypair,
    )?;
    let quic = quic::tokio::Transport::new(quic::Config::new(keypair))
        .map(|(peer, muxer), _| (peer, StreamMuxerBox::new(muxer)))
        .boxed();
    let direct = either(quic, tcp);
    Ok(dns::tokio::Transport::system(direct)
        .map_err(net_err)?
        .boxed())
}

#[cfg(feature = "embedded-tor")]
fn embedded_tor(keypair: &Keypair, config: &Config) -> Result<BoxedTransport> {
    let dir = config.data_dir.join("tor");
    let tor = libp2p_community_tor::TorTransport::from_directories(
        &dir.join("state"),
        &dir.join("cache"),
        // IP addresses are dialed through Tor as well, never directly.
        libp2p_community_tor::AddressConversion::IpAndDns,
    )
    .map_err(|e| net_err(format!("Tor could not start: {e}")))?;
    secure(tor, keypair)
}

#[cfg(not(feature = "embedded-tor"))]
fn embedded_tor(_: &Keypair, _: &Config) -> Result<BoxedTransport> {
    Err(net_err(
        "this build has no embedded Tor client; set `tor_proxy` to a running Tor daemon",
    ))
}

/// Starts the node, begins listening and dials the bootstrap nodes.
pub async fn spawn(
    keypair: Keypair,
    config: &Config,
    handler: Arc<dyn RequestHandler>,
) -> Result<Node> {
    let peer_id = keypair.public().to_peer_id();
    let hidden = config.privacy == Privacy::Tor;
    let patience = if hidden { TOR_FACTOR } else { 1 };
    let relay_enabled = config.relay == Some(true) && !hidden;

    let mut kad_config = kad::Config::new(StreamProtocol::new(KAD_PROTOCOL));
    kad_config
        .set_query_timeout(QUERY_TIMEOUT * patience)
        // Nothing is stored before this node has verified it.
        .set_record_filtering(kad::StoreInserts::FilterBoth)
        .set_max_packet_size(64 * 1024)
        .set_record_ttl(Some(Duration::from_secs(48 * 3600)))
        .set_provider_record_ttl(Some(Duration::from_secs(48 * 3600)))
        .set_provider_publication_interval(Some(Duration::from_secs(12 * 3600)));
    let store = kad::store::MemoryStore::with_config(
        peer_id,
        kad::store::MemoryStoreConfig {
            max_records: 16 * 1024,
            max_value_bytes: crate::record::MAX_RECORD_SIZE,
            max_provided_keys: 16 * 1024,
            ..Default::default()
        },
    );
    let mut kademlia = kad::Behaviour::with_config(peer_id, store, kad_config);
    // Without configured entry points this is a local network, where every node
    // has to help. Otherwise nodes behind a router stay clients until they
    // turn out to be reachable.
    let dht_server = !hidden && config.dht_server.unwrap_or(config.bootstrap.is_empty());
    kademlia.set_mode(Some(if dht_server {
        kad::Mode::Server
    } else {
        kad::Mode::Client
    }));

    let codec = rr::cbor::codec::Codec::default()
        .set_request_size_maximum(MAX_REQUEST_SIZE)
        .set_response_size_maximum(MAX_RESPONSE_SIZE);
    let exchange = rr::Behaviour::with_codec(
        codec,
        [(
            StreamProtocol::new(EXCHANGE_PROTOCOL),
            rr::ProtocolSupport::Full,
        )],
        rr::Config::default()
            .with_request_timeout(REQUEST_TIMEOUT * patience)
            .with_max_concurrent_streams(256),
    );
    let limits = if relay_enabled {
        (256, 1024)
    } else {
        (128, 256)
    };
    let limits = libp2p_connection_limits::ConnectionLimits::default()
        .with_max_pending_incoming(Some(64))
        .with_max_pending_outgoing(Some(64))
        .with_max_established_incoming(Some(limits.0))
        .with_max_established(Some(limits.1))
        .with_max_established_per_peer(Some(4));
    let mdns = if config.mdns && !hidden {
        match mdns::tokio::Behaviour::new(mdns::Config::default(), peer_id) {
            Ok(mdns) => Some(mdns),
            Err(e) => {
                tracing::warn!("local discovery is unavailable: {e}");
                None
            }
        }
    } else {
        None
    };
    let (relay_transport, relay_client) = relay::client::new(peer_id);
    let behaviour = Behaviour {
        limits: libp2p_connection_limits::Behaviour::new(limits),
        kad: kademlia,
        identify: identify::Behaviour::new(
            identify::Config::new(IDENTIFY_PROTOCOL.into(), keypair.public())
                .with_agent_version(format!("alternet/{}", env!("CARGO_PKG_VERSION")))
                .with_hide_listen_addrs(hidden),
        ),
        exchange,
        relay_client,
        relay_server: relay_enabled
            .then(|| relay::Behaviour::new(peer_id, relay::Config::default()))
            .into(),
        dcutr: (!hidden).then(|| dcutr::Behaviour::new(peer_id)).into(),
        mdns: mdns.into(),
        upnp: (config.upnp && !hidden)
            .then(upnp::tokio::Behaviour::default)
            .into(),
    };
    // Relay addresses first: the DNS transport must not resolve inside them.
    let transport = either(
        secure(relay_transport, &keypair)?,
        base_transport(&keypair, config).await?,
    );
    let mut swarm = Swarm::new(
        transport,
        behaviour,
        peer_id,
        libp2p::swarm::Config::with_tokio_executor()
            .with_idle_connection_timeout(Duration::from_secs(120)),
    );
    // In Tor mode announcing one would reveal the address Tor is meant to hide.
    if !hidden {
        for addr in config.external_addrs()? {
            swarm.add_external_address(addr);
        }
    }
    start_listening(&mut swarm, config, hidden)?;
    let bootstrap = config.bootstrap_addrs()?;

    let (commands, inbox) = mpsc::channel(256);
    let (changes_tx, changes) = watch::channel(0);
    let node = Node(Arc::new(Shared {
        commands,
        peer_id,
        privacy: config.privacy,
        onion_hops: config.onion_hops,
        relay_cache: tokio::sync::Mutex::new(None),
        changes,
    }));
    let relay_secret = Arc::new(identity::relay_secret(&keypair)?);
    let event_loop = EventLoop {
        swarm,
        node: Arc::downgrade(&node.0),
        handler,
        relay_secret: relay_enabled.then(|| relay_secret.clone()),
        bootstrap,
        auto_dht: config.dht_server.is_none() && !hidden,
        serving: Arc::new(Semaphore::new(MAX_SERVING)),
        serving_per_peer: HashMap::new(),
        queries: HashMap::new(),
        sent: HashMap::new(),
        listens: HashMap::new(),
        dials: HashMap::new(),
        peers: HashMap::new(),
        foreign: HashSet::new(),
        listen_addrs: HashMap::new(),
        relays: HashMap::new(),
        circuits: HashMap::new(),
        changes: changes_tx,
    };
    tokio::spawn(event_loop.run(inbox));

    if relay_enabled {
        let record = SignedRecord::create(
            &keypair,
            RecordKind::RelayKey,
            "",
            crate::util::now_secs(),
            &RelayKey {
                x25519: x25519_public(&relay_secret),
            },
        )?;
        tokio::spawn(announce_relay(Arc::downgrade(&node.0), record));
    }
    if matches!(config.privacy, Privacy::Padded) {
        tokio::spawn(cover_traffic(Arc::downgrade(&node.0)));
    }
    Ok(node)
}

fn start_listening(swarm: &mut Swarm<Behaviour>, config: &Config, hidden: bool) -> Result<()> {
    if hidden {
        // The embedded client can host an onion service; a SOCKS proxy cannot.
        #[cfg(feature = "embedded-tor")]
        if config.tor_proxy.trim().is_empty() {
            let addr: Multiaddr = "/dns/local.onion/tcp/4001".parse().expect("valid address");
            if let Err(e) = swarm.listen_on(addr) {
                tracing::warn!("no onion service: {e}");
            }
        }
        return Ok(());
    }
    let port = config.port;
    // IPv4 is required; IPv6 is missing on some systems.
    for addr in [
        format!("/ip4/0.0.0.0/tcp/{port}"),
        format!("/ip4/0.0.0.0/udp/{port}/quic-v1"),
    ] {
        swarm
            .listen_on(addr.parse().expect("valid address"))
            .map_err(|e| net_err(format!("cannot listen on port {port}: {e}")))?;
    }
    for addr in [
        format!("/ip6/::/tcp/{port}"),
        format!("/ip6/::/udp/{port}/quic-v1"),
    ] {
        if let Err(e) = swarm.listen_on(addr.parse().expect("valid address")) {
            tracing::debug!("not listening on {addr}: {e}");
        }
    }
    Ok(())
}

fn upgrade(node: &std::sync::Weak<Shared>) -> Option<Node> {
    node.upgrade().map(Node)
}

async fn announce_relay(node: std::sync::Weak<Shared>, record: SignedRecord) {
    let mut wait = Duration::from_secs(1);
    loop {
        tokio::time::sleep(wait).await;
        let Some(node) = upgrade(&node) else { return };
        let stored = node.put_record(record.clone()).await.unwrap_or(false);
        let provided = node.provide(relays_key()).await.is_ok();
        wait = if stored && provided {
            Duration::from_secs(3600)
        } else {
            (wait * 2).min(Duration::from_secs(300))
        };
    }
}

/// Sends requests for random blocks at random times, so that an observer cannot
/// tell from the traffic alone when something is really requested.
async fn cover_traffic(node: std::sync::Weak<Shared>) {
    loop {
        tokio::time::sleep(Duration::from_millis(15_000 + random_below(30_000))).await;
        let Some(node) = upgrade(&node) else { return };
        let Ok(status) = node.status().await else {
            return;
        };
        if status.peers.is_empty() {
            continue;
        }
        let peer = status.peers[random_below(status.peers.len() as u64) as usize].0;
        if let Ok(wire) = Wire::pack(&cover_request()) {
            let _ = node.ask(|tx| Command::Send(peer, wire, tx)).await;
        }
    }
}

// ---------------------------------------------------------------------------
// Event loop
// ---------------------------------------------------------------------------

enum Query {
    Put(Reply<bool>),
    Get([u8; 32], Vec<SignedRecord>, Reply<Vec<SignedRecord>>),
    Provide(Reply<()>),
    Providers(HashSet<PeerId>, Reply<Vec<PeerId>>),
    Peer(PeerId, Reply<Vec<Multiaddr>>),
}

struct PeerState {
    address: Multiaddr,
    /// Whether `address` was dialed by us, so it can be dialed again.
    dialed: bool,
    connections: u32,
    listen_addrs: Vec<Multiaddr>,
}

struct EventLoop {
    swarm: Swarm<Behaviour>,
    node: std::sync::Weak<Shared>,
    handler: Arc<dyn RequestHandler>,
    /// Present when this node relays onion packets.
    relay_secret: Option<Arc<SecretKey>>,
    bootstrap: Vec<Multiaddr>,
    auto_dht: bool,
    serving: Arc<Semaphore>,
    serving_per_peer: HashMap<PeerId, usize>,
    queries: HashMap<kad::QueryId, Query>,
    sent: HashMap<rr::OutboundRequestId, Reply<Wire>>,
    listens: HashMap<ListenerId, Reply<Multiaddr>>,
    dials: HashMap<libp2p::swarm::ConnectionId, Reply<PeerId>>,
    peers: HashMap<PeerId, PeerState>,
    /// Peers that turned out to run another libp2p program, such as AlterChat.
    foreign: HashSet<PeerId>,
    listen_addrs: HashMap<ListenerId, Vec<Multiaddr>>,
    /// Peers offering circuit relaying, with an address to reach them.
    relays: HashMap<PeerId, Multiaddr>,
    circuits: HashMap<ListenerId, PeerId>,
    changes: watch::Sender<u64>,
}

impl EventLoop {
    async fn run(mut self, mut inbox: mpsc::Receiver<Command>) {
        self.dial_bootstrap();
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                command = inbox.recv() => match command {
                    Some(command) => self.on_command(command),
                    None => return,
                },
                event = self.swarm.select_next_some() => self.on_event(event),
                _ = tick.tick() => {
                    if self.peers.is_empty() {
                        self.dial_bootstrap();
                    }
                    self.reserve_circuits();
                }
            }
        }
    }

    fn dial_bootstrap(&mut self) {
        for addr in self.bootstrap.clone() {
            if let Err(e) = self.swarm.dial(addr.clone()) {
                tracing::debug!("cannot dial {addr}: {e}");
            }
        }
    }

    fn on_command(&mut self, command: Command) {
        let kad = &mut self.swarm.behaviour_mut().kad;
        match command {
            Command::Listen(addr, reply) => match self.swarm.listen_on(addr) {
                Ok(id) => {
                    self.listens.insert(id, reply);
                }
                Err(e) => drop(reply.send(Err(net_err(e)))),
            },
            Command::Dial(opts, reply) => {
                let peer = opts.get_peer_id();
                if let Some(peer) = peer.filter(|p| self.swarm.is_connected(p)) {
                    let _ = reply.send(Ok(peer));
                    return;
                }
                let id = opts.connection_id();
                match self.swarm.dial(opts) {
                    Ok(()) => {
                        self.dials.insert(id, reply);
                    }
                    Err(e) => drop(reply.send(Err(net_err(e)))),
                }
            }
            Command::PutRecord(record, reply) => {
                let value = match record.to_bytes() {
                    Ok(value) => value,
                    Err(e) => return drop(reply.send(Err(e))),
                };
                let record = kad::Record::new(kad::RecordKey::new(&record.key()), value);
                match kad.put_record(record, kad::Quorum::One) {
                    Ok(id) => {
                        self.queries.insert(id, Query::Put(reply));
                    }
                    Err(e) => drop(reply.send(Err(net_err(e)))),
                }
            }
            Command::GetRecords(key, reply) => {
                let id = kad.get_record(kad::RecordKey::new(&key));
                self.queries.insert(id, Query::Get(key, Vec::new(), reply));
            }
            Command::Provide(key, reply) => match kad.start_providing(kad::RecordKey::new(&key)) {
                Ok(id) => {
                    self.queries.insert(id, Query::Provide(reply));
                }
                Err(e) => drop(reply.send(Err(net_err(e)))),
            },
            Command::StopProviding(key) => kad.stop_providing(&kad::RecordKey::new(&key)),
            Command::FindProviders(key, reply) => {
                let id = kad.get_providers(kad::RecordKey::new(&key));
                self.queries
                    .insert(id, Query::Providers(HashSet::new(), reply));
            }
            Command::FindPeer(peer, reply) => {
                let id = kad.get_closest_peers(peer);
                self.queries.insert(id, Query::Peer(peer, reply));
            }
            Command::Send(peer, wire, reply) => {
                let id = self
                    .swarm
                    .behaviour_mut()
                    .exchange
                    .send_request(&peer, wire);
                self.sent.insert(id, reply);
            }
            Command::Answer(peer, channel, wire) => {
                if let Some(count) = self.serving_per_peer.get_mut(&peer) {
                    *count -= 1;
                    if *count == 0 {
                        self.serving_per_peer.remove(&peer);
                    }
                }
                let _ = self
                    .swarm
                    .behaviour_mut()
                    .exchange
                    .send_response(channel, wire);
            }
            Command::Status(reply) => {
                let _ = reply.send(Status {
                    peers: self
                        .peers
                        .iter()
                        .map(|(id, p)| (*id, p.address.clone()))
                        .collect(),
                    listening: self.swarm.listeners().cloned().collect(),
                    external: self.swarm.external_addresses().cloned().collect(),
                    dialable: self.dialable(),
                    dht_server: self.swarm.behaviour().kad.mode() == kad::Mode::Server,
                });
            }
        }
    }

    fn on_event(&mut self, event: SwarmEvent<BehaviourEvent>) {
        match event {
            SwarmEvent::Behaviour(BehaviourEvent::Kad(event)) => self.on_kad(event),
            SwarmEvent::Behaviour(BehaviourEvent::Exchange(event)) => self.on_exchange(event),
            SwarmEvent::Behaviour(BehaviourEvent::Identify(identify::Event::Received {
                peer_id,
                info,
                ..
            })) => self.on_identified(peer_id, info),
            SwarmEvent::Behaviour(BehaviourEvent::Mdns(mdns::Event::Discovered(found))) => {
                for (peer, addr) in found {
                    if self.foreign.contains(&peer) {
                        continue;
                    }
                    let opts = DialOpts::peer_id(peer)
                        .condition(PeerCondition::DisconnectedAndNotDialing)
                        .addresses(vec![addr])
                        .build();
                    let _ = self.swarm.dial(opts);
                }
            }
            SwarmEvent::Behaviour(BehaviourEvent::Upnp(upnp::Event::NewExternalAddr {
                external_addr,
                ..
            })) => {
                tracing::info!("the router forwards {external_addr}");
            }
            SwarmEvent::NewListenAddr {
                address,
                listener_id,
            } => {
                tracing::info!("listening on {address}");
                #[cfg(feature = "embedded-tor")]
                if libp2p_community_tor::is_onion_multiaddr(&address) {
                    self.swarm.add_external_address(address.clone());
                }
                self.listen_addrs
                    .entry(listener_id)
                    .or_default()
                    .push(address.clone());
                if let Some(reply) = self.listens.remove(&listener_id) {
                    let _ = reply.send(Ok(address));
                }
            }
            SwarmEvent::ListenerClosed {
                listener_id,
                reason,
                ..
            } => {
                self.listen_addrs.remove(&listener_id);
                if let Some(relay) = self.circuits.remove(&listener_id) {
                    tracing::debug!("lost the reservation with relay {relay}");
                    self.relays.remove(&relay);
                    self.reserve_circuits();
                }
                if let Some(reply) = self.listens.remove(&listener_id) {
                    let reason = reason
                        .err()
                        .map_or_else(|| "closed".into(), |e| e.to_string());
                    let _ = reply.send(Err(net_err(reason)));
                }
            }
            SwarmEvent::ConnectionEstablished {
                peer_id,
                connection_id,
                endpoint,
                ..
            } => {
                if let Some(reply) = self.dials.remove(&connection_id) {
                    let _ = reply.send(Ok(peer_id));
                }
                if self.foreign.contains(&peer_id) {
                    let _ = self.swarm.disconnect_peer_id(peer_id);
                    return;
                }
                if let ConnectedPoint::Listener { send_back_addr, .. } = &endpoint
                    && !endpoint.is_relayed()
                    && ip_of(send_back_addr).is_some_and(is_public_ip)
                {
                    // Somebody reached us from the internet without help.
                    self.confirm_public_listeners();
                }
                let state = self.peers.entry(peer_id).or_insert_with(|| PeerState {
                    address: endpoint.get_remote_address().clone(),
                    dialed: false,
                    connections: 0,
                    listen_addrs: Vec::new(),
                });
                state.connections += 1;
                // Prefer to remember an address that can be dialed again.
                if endpoint.is_dialer() {
                    state.address = endpoint.get_remote_address().clone();
                    state.dialed = true;
                }
            }
            SwarmEvent::ConnectionClosed { peer_id, .. } => {
                if let Some(state) = self.peers.get_mut(&peer_id) {
                    state.connections -= 1;
                    if state.connections == 0 {
                        self.peers.remove(&peer_id);
                    }
                }
            }
            SwarmEvent::OutgoingConnectionError {
                connection_id,
                error,
                ..
            } => {
                if let Some(reply) = self.dials.remove(&connection_id) {
                    let _ = reply.send(Err(net_err(error)));
                } else {
                    tracing::debug!("connection failed: {error}");
                }
            }
            SwarmEvent::ExternalAddrConfirmed { address } => {
                tracing::info!("reachable at {address}");
                if self.auto_dht && !is_relayed(&address) {
                    self.swarm
                        .behaviour_mut()
                        .kad
                        .set_mode(Some(kad::Mode::Server));
                }
                self.changes.send_modify(|n| *n += 1);
            }
            SwarmEvent::ExternalAddrExpired { .. } => self.changes.send_modify(|n| *n += 1),
            _ => {}
        }
    }

    /// One address per peer, with the peer id at the end.
    fn dialable(&self) -> Vec<Multiaddr> {
        self.peers
            .iter()
            .filter_map(|(peer, state)| {
                let addr = if state.dialed {
                    state.address.clone()
                } else {
                    state.listen_addrs.first()?.clone()
                };
                (!is_relayed(&addr)).then(|| addr.with_p2p(*peer).ok())?
            })
            .collect()
    }

    fn confirm_public_listeners(&mut self) {
        let public: Vec<Multiaddr> = self
            .swarm
            .listeners()
            .filter(|a| !is_relayed(a) && ip_of(a).is_some_and(is_public_ip))
            .cloned()
            .collect();
        for addr in public {
            self.swarm.add_external_address(addr);
        }
    }

    fn on_identified(&mut self, peer: PeerId, info: identify::Info) {
        // Discovery in the local network finds every libp2p program.
        if !info.protocol_version.starts_with(IDENTIFY_PREFIX) {
            tracing::debug!("{peer} is not an AlterNet node");
            if self.foreign.len() >= MAX_FOREIGN {
                self.foreign.clear();
            }
            self.foreign.insert(peer);
            self.peers.remove(&peer);
            let _ = self.swarm.disconnect_peer_id(peer);
            return;
        }
        // On the open internet only public addresses are useful, but a peer in
        // the same network is reached under its private one.
        let connected_locally = self
            .peers
            .get(&peer)
            .and_then(|p| ip_of(&p.address))
            .is_none_or(|ip| !is_public_ip(ip));
        let addrs: Vec<Multiaddr> = info
            .listen_addrs
            .into_iter()
            .take(16)
            .filter(|a| connected_locally || is_relayed(a) || ip_of(a).is_none_or(is_public_ip))
            .collect();
        let dht = info.protocols.iter().any(|p| p.as_ref() == KAD_PROTOCOL);
        if dht {
            for addr in &addrs {
                self.swarm
                    .behaviour_mut()
                    .kad
                    .add_address(&peer, addr.clone());
            }
            let _ = self.swarm.behaviour_mut().kad.bootstrap();
        }
        if info.protocols.contains(&relay::HOP_PROTOCOL_NAME) {
            let dialed = self
                .peers
                .get(&peer)
                .map(|p| p.address.clone())
                .filter(|a| !is_relayed(a));
            if let Some(addr) = dialed.or_else(|| addrs.first().cloned()) {
                self.relays.insert(peer, addr);
                self.reserve_circuits();
            }
        }
        if let Some(state) = self.peers.get_mut(&peer) {
            state.listen_addrs = addrs;
        }
    }

    /// Nodes behind a router stay reachable through up to two relays.
    fn reserve_circuits(&mut self) {
        let reachable = self.swarm.external_addresses().any(|a| !is_relayed(a));
        if reachable || self.relay_secret.is_some() {
            return;
        }
        let taken: HashSet<PeerId> = self.circuits.values().copied().collect();
        let free: Vec<(PeerId, Multiaddr)> = self
            .relays
            .iter()
            .filter(|(p, _)| !taken.contains(p) && self.swarm.is_connected(p))
            .map(|(p, a)| (*p, a.clone()))
            .take(MAX_RESERVATIONS.saturating_sub(taken.len()))
            .collect();
        for (relay, mut addr) in free {
            while matches!(addr.iter().last(), Some(Protocol::P2p(_))) {
                addr.pop();
            }
            let addr = addr.with(Protocol::P2p(relay)).with(Protocol::P2pCircuit);
            match self.swarm.listen_on(addr) {
                Ok(id) => {
                    self.circuits.insert(id, relay);
                }
                Err(e) => tracing::debug!("no reservation with {relay}: {e}"),
            }
        }
    }

    fn on_kad(&mut self, event: kad::Event) {
        match event {
            kad::Event::InboundRequest { request } => match request {
                kad::InboundRequest::PutRecord {
                    record: Some(record),
                    ..
                } => self.store_record(record),
                kad::InboundRequest::AddProvider {
                    record: Some(mut record),
                } => {
                    // Peers without a public address announce none. In a local
                    // network the addresses they told us directly are what others need.
                    if record.addresses.is_empty()
                        && let Some(state) = self.peers.get(&record.provider)
                    {
                        record.addresses = state.listen_addrs.clone();
                    }
                    record.addresses.truncate(8);
                    if let Err(e) = self
                        .swarm
                        .behaviour_mut()
                        .kad
                        .store_mut()
                        .add_provider(record)
                    {
                        tracing::debug!("provider record not stored: {e}");
                    }
                }
                _ => {}
            },
            kad::Event::OutboundQueryProgressed {
                id, result, step, ..
            } => self.on_query(id, result, step.last),
            _ => {}
        }
    }

    /// Stores a record offered by another node if it is valid and not older than ours.
    fn store_record(&mut self, record: kad::Record) {
        let new = match SignedRecord::open_for_key(record.key.as_ref(), &record.value) {
            Ok(new) => new,
            Err(e) => {
                tracing::debug!("refused a record: {e}");
                return;
            }
        };
        let store = self.swarm.behaviour_mut().kad.store_mut();
        let outdated = store
            .get(&record.key)
            .and_then(|old| SignedRecord::from_bytes(&old.value).ok())
            .is_some_and(|old| old != new && !new.supersedes(&old));
        if outdated {
            return;
        }
        if let Err(e) = store.put(record) {
            tracing::debug!("record not stored: {e}");
        }
    }

    fn on_query(&mut self, id: kad::QueryId, result: kad::QueryResult, last: bool) {
        let mut enough = false;
        if let Some(query) = self.queries.get_mut(&id) {
            match (query, &result) {
                (
                    Query::Get(key, found, _),
                    kad::QueryResult::GetRecord(Ok(kad::GetRecordOk::FoundRecord(r))),
                ) => match SignedRecord::open_for_key(key, &r.record.value) {
                    Ok(record) => {
                        found.push(record);
                        enough = found.len() >= ENOUGH_RECORDS;
                    }
                    Err(e) => tracing::debug!("ignoring an invalid record: {e}"),
                },
                (
                    Query::Providers(found, _),
                    kad::QueryResult::GetProviders(Ok(kad::GetProvidersOk::FoundProviders {
                        providers,
                        ..
                    })),
                ) => {
                    for peer in providers {
                        // Their addresses are only known while the query runs.
                        if found.insert(*peer)
                            && found.len() <= ENOUGH_PROVIDERS
                            && peer != self.swarm.local_peer_id()
                            && !self.swarm.is_connected(peer)
                        {
                            let opts = DialOpts::peer_id(*peer)
                                .condition(PeerCondition::DisconnectedAndNotDialing)
                                .build();
                            let _ = self.swarm.dial(opts);
                        }
                    }
                    enough = found.len() >= ENOUGH_PROVIDERS;
                }
                _ => {}
            }
        }
        if enough && let Some(mut query) = self.swarm.behaviour_mut().kad.query_mut(&id) {
            query.finish();
        }
        if !last && !enough {
            return;
        }
        match self.queries.remove(&id) {
            Some(Query::Put(reply)) => {
                // Without peers the record is kept locally, which is not an error.
                let stored = matches!(result, kad::QueryResult::PutRecord(Ok(_)));
                let _ = reply.send(Ok(stored));
            }
            Some(Query::Get(_, found, reply)) => drop(reply.send(Ok(found))),
            Some(Query::Provide(reply)) => drop(reply.send(Ok(()))),
            Some(Query::Providers(found, reply)) => {
                let _ = reply.send(Ok(found.into_iter().take(ENOUGH_PROVIDERS).collect()));
            }
            Some(Query::Peer(peer, reply)) => {
                let peers = match result {
                    kad::QueryResult::GetClosestPeers(Ok(ok)) => ok.peers,
                    kad::QueryResult::GetClosestPeers(Err(
                        kad::GetClosestPeersError::Timeout { peers, .. },
                    )) => peers,
                    _ => Vec::new(),
                };
                let addrs = peers
                    .into_iter()
                    .find(|p| p.peer_id == peer)
                    .map(|p| p.addrs)
                    .unwrap_or_default();
                let _ = reply.send(Ok(addrs));
            }
            None => {}
        }
    }

    fn on_exchange(&mut self, event: rr::Event<Wire, Wire>) {
        match event {
            rr::Event::Message {
                peer,
                message:
                    rr::Message::Request {
                        request, channel, ..
                    },
                ..
            } => self.serve(peer, request, channel),
            rr::Event::Message {
                message:
                    rr::Message::Response {
                        request_id,
                        response,
                    },
                ..
            } => {
                if let Some(reply) = self.sent.remove(&request_id) {
                    let _ = reply.send(Ok(response));
                }
            }
            rr::Event::OutboundFailure {
                request_id, error, ..
            } => {
                if let Some(reply) = self.sent.remove(&request_id) {
                    let _ = reply.send(Err(net_err(error)));
                }
            }
            _ => {}
        }
    }

    fn serve(&mut self, peer: PeerId, wire: Wire, channel: rr::ResponseChannel<Wire>) {
        let count = self.serving_per_peer.entry(peer).or_default();
        *count += 1;
        let permit = (*count <= MAX_SERVING_PER_PEER)
            .then(|| self.serving.clone().try_acquire_owned().ok())
            .flatten();
        let Some(node) = upgrade(&self.node) else {
            return;
        };
        let handler = self.handler.clone();
        let secret = self.relay_secret.clone();
        tokio::spawn(async move {
            let response = respond(&node, handler, secret, wire, permit).await;
            if let Ok(wire) = Wire::pack(&response) {
                let _ = node.send(Command::Answer(peer, channel, wire)).await;
            }
        });
    }
}

async fn respond(
    node: &Node,
    handler: Arc<dyn RequestHandler>,
    secret: Option<Arc<SecretKey>>,
    wire: Wire,
    permit: Option<OwnedSemaphorePermit>,
) -> Response {
    let Some(_permit) = permit else {
        return Response::Busy;
    };
    match (wire.unpack::<Request>(), secret) {
        (Ok(Request::Onion(packet)), Some(secret)) => node
            .relay_onion(&secret, packet)
            // Boxed because relaying sends requests itself.
            .boxed()
            .await
            .unwrap_or(Response::NotFound),
        (Ok(Request::Onion(_)), None) | (Err(_), _) => Response::NotFound,
        (Ok(request), _) => handler.handle(request).await,
    }
}

fn is_relayed(addr: &Multiaddr) -> bool {
    addr.iter().any(|p| p == Protocol::P2pCircuit)
}

fn ip_of(addr: &Multiaddr) -> Option<IpAddr> {
    addr.iter().find_map(|p| match p {
        Protocol::Ip4(ip) => Some(ip.into()),
        Protocol::Ip6(ip) => Some(ip.into()),
        _ => None,
    })
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_documentation()
                || ip.is_multicast()
                // Carrier-grade NAT, 100.64.0.0/10
                || (a == 100 && b & 0xc0 == 64))
        }
        IpAddr::V6(ip) => {
            let first = ip.segments()[0];
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_ip_detection() {
        for (ip, public) in [
            ("8.8.8.8", true),
            ("192.168.1.5", false),
            ("100.64.3.1", false),
            ("100.128.0.1", true),
            ("127.0.0.1", false),
            ("2001:4860:4860::8888", true),
            ("fd00::1", false),
            ("fe80::1", false),
        ] {
            assert_eq!(is_public_ip(ip.parse().unwrap()), public, "{ip}");
        }
    }
}
