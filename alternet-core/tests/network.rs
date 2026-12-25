//! Several real nodes talking over the loopback interface.

use alternet_core::apps::Capability;
use alternet_core::client::{Client, Page, PublishOptions};
use alternet_core::{AlterNetError, Config, Privacy};
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;

struct Peer {
    client: Client,
    _dir: TempDir,
}

fn config(dir: &Path) -> Config {
    Config {
        mdns: false,
        upnp: false,
        quota: "100MB".into(),
        privacy: Privacy::Clear,
        dht_server: Some(true),
        ..Config::with_data_dir(dir)
    }
}

async fn address(client: &Client) -> String {
    let node = client.node().unwrap();
    for _ in 0..100 {
        let status = node.status().await.unwrap();
        let mut listening = status.listening.iter().map(ToString::to_string);
        if let Some(addr) = listening.find(|a| a.starts_with("/ip4/127.0.0.1/tcp")) {
            return format!("{addr}/p2p/{}", node.peer_id());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the node does not listen");
}

async fn peer_with(bootstrap: &[&Peer], change: impl FnOnce(&mut Config)) -> Peer {
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(dir.path());
    for peer in bootstrap {
        config.bootstrap.push(address(&peer.client).await);
    }
    change(&mut config);
    let client = Client::open(config, None).unwrap();
    client.go_online().await.unwrap();
    if !bootstrap.is_empty() {
        let node = client.node().unwrap();
        assert!(node.wait_connected(Duration::from_secs(10)).await.unwrap());
        // Lets the nodes exchange their protocols and addresses.
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Peer { client, _dir: dir }
}

async fn peer(bootstrap: &[&Peer]) -> Peer {
    peer_with(bootstrap, |_| {}).await
}

fn site(files: &[(&str, &[u8])]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, data) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }
    dir
}

async fn text(client: &Client, uri: &str) -> Result<String, AlterNetError> {
    let target = client.resolve(uri).await?;
    match client.read(target.author, &target.path, 1 << 24).await? {
        Page::File { data, .. } => Ok(String::from_utf8_lossy(&data).into_owned()),
        Page::Directory(_) => Ok("<directory>".into()),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn publish_and_read_through_a_third_node() {
    let hub = peer(&[]).await;
    let author = peer(&[&hub]).await;
    let reader = peer(&[&hub]).await;
    let big: Vec<u8> = (0..2_000_000u32).map(|i| (i % 251) as u8).collect();
    let dir = site(&[
        ("index.html", b"<title>Hello</title>one"),
        ("sub/page.txt", b"a page"),
        ("big.bin", &big),
    ]);
    let options = PublishOptions {
        tags: vec!["Demo".into()],
        ..Default::default()
    };
    let published = author.client.publish(dir.path(), options).await.unwrap();
    assert!(published.announced);
    assert_eq!(published.site.title, "Hello");
    assert_eq!(published.files, 3);

    let id = author.client.author();
    let uri = format!("alter://{}", id.host());
    assert!(text(&reader.client, &uri).await.unwrap().ends_with("one"));
    let page = text(&reader.client, &format!("{uri}/sub/page.txt")).await;
    assert_eq!(page.unwrap(), "a page");
    let missing = text(&reader.client, &format!("{uri}/nope")).await;
    assert!(matches!(missing, Err(AlterNetError::NotFound(_))));

    let found = reader.client.search("demo").await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].address, id.host());

    let dest = tempfile::tempdir().unwrap();
    let dest = dest.path().join("copy");
    reader.client.download(id, &dest).await.unwrap();
    assert_eq!(std::fs::read(dest.join("big.bin")).unwrap(), big);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pinned_site_survives_its_author() {
    let hub = peer(&[]).await;
    let author = peer(&[&hub]).await;
    let keeper = peer(&[&hub]).await;
    let dir = site(&[("index.html", b"version 1")]);
    let options = PublishOptions::default();
    author.client.publish(dir.path(), options).await.unwrap();
    let id = author.client.author();
    keeper.client.pin(id).await.unwrap();
    drop(author);

    let reader = peer(&[&hub]).await;
    assert_eq!(text(&reader.client, &id.uri()).await.unwrap(), "version 1");
    // Having read a site does not make the reader a provider of it.
    keeper.client.unpin(id).await.unwrap();
    drop(keeper);
    let late = peer(&[&hub, &reader]).await;
    assert!(text(&late.client, &id.uri()).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn encrypted_sites_need_the_passphrase() {
    let author = peer(&[]).await;
    let reader = peer(&[&author]).await;
    let dir = site(&[("index.html", b"<title>T</title>secret")]);
    let options = PublishOptions {
        passphrase: Some("correct horse".into()),
        ..Default::default()
    };
    let published = author.client.publish(dir.path(), options).await.unwrap();
    assert_eq!(published.site.title, "", "the title must not leak");
    let id = author.client.author();
    let locked = text(&reader.client, &id.uri()).await;
    assert!(matches!(locked, Err(AlterNetError::PassphraseRequired)));
    assert!(reader.client.unlock(id, "wrong").await.is_err());
    assert!(text(&reader.client, &id.uri()).await.is_err());
    reader.client.unlock(id, "correct horse").await.unwrap();
    let page = text(&reader.client, &id.uri()).await.unwrap();
    assert!(page.contains("secret"));
}

#[tokio::test(flavor = "multi_thread")]
async fn names_trust_and_subnames() {
    let hub = peer(&[]).await;
    let alice = peer(&[&hub]).await;
    let bob = peer(&[&hub]).await;
    let carol = peer(&[&hub]).await;
    let (a, b, c) = (
        alice.client.author(),
        bob.client.author(),
        carol.client.author(),
    );
    bob.client
        .edit_names(|n| {
            n.set_name("alice", a)?;
            n.set_zone("notes", Some(c))?;
            n.set_shared(true)
        })
        .unwrap();
    assert!(bob.client.announce_all().await.unwrap());

    let unknown = carol.client.resolve("alice").await;
    assert!(matches!(unknown, Err(AlterNetError::UnknownName(_))));
    carol.client.edit_names(|n| n.set_trusted(b, true)).unwrap();
    let resolved = carol.client.resolve("alter://alice/x").await.unwrap();
    assert_eq!((resolved.author, resolved.via), (a, Some(b)));
    assert_eq!(resolved.path, "/x");
    let subname = format!("notes.{}", b.host());
    let sub = carol.client.resolve(&subname).await.unwrap();
    assert_eq!(sub.author, c);
}

#[tokio::test(flavor = "multi_thread")]
async fn boards_spread_posts() {
    let hub = peer(&[]).await;
    let alice = peer(&[&hub]).await;
    let bob = peer(&[&hub]).await;
    alice.client.follow_board("general").await.unwrap();
    let first = bob.client.post("general", None, "Hi", "first").await;
    let (id, received) = first.unwrap();
    assert_eq!(received, 1);
    let reply = alice.client.post("general", Some(id), "", "reply").await;
    assert_eq!(reply.unwrap().1, 1);
    let reader = peer(&[&hub]).await;
    let board = reader.client.board("general").await.unwrap();
    assert_eq!(board.len(), 2);
    assert!(reader.client.followed_boards().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn onion_mode_reads_through_relays_or_not_at_all() {
    let hub = peer(&[]).await;
    // DHT servers contact each other as part of normal upkeep. As plain clients,
    // reader and author can only meet if the reader asks the author directly.
    let author = peer_with(&[&hub], |c| c.dht_server = Some(false)).await;
    let dir = site(&[("index.html", b"<title>t</title>via relays")]);
    let options = PublishOptions::default();
    author.client.publish(dir.path(), options).await.unwrap();
    let uri = author.client.author().uri();

    let reader = peer_with(&[&hub], |c| {
        c.privacy = Privacy::Onion;
        c.dht_server = Some(false);
    })
    .await;
    let refused = text(&reader.client, &uri).await;
    assert!(
        matches!(refused, Err(AlterNetError::Network(_))),
        "{refused:?}"
    );

    let _r1 = peer_with(&[&hub], |c| c.relay = Some(true)).await;
    let _r2 = peer_with(&[&hub], |c| c.relay = Some(true)).await;
    let _r3 = peer_with(&[&hub], |c| c.relay = Some(true)).await;
    let mut result = Err(AlterNetError::Network(String::new()));
    for _ in 0..20 {
        result = text(&reader.client, &uri).await;
        if result.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(result.unwrap().contains("via relays"));
    // The reader never connected to the author.
    let status = reader.client.node().unwrap().status().await.unwrap();
    let author_peer = author.client.node().unwrap().peer_id();
    assert!(status.peers.iter().all(|(p, _)| *p != author_peer));
}

#[tokio::test(flavor = "multi_thread")]
async fn apps_run_with_granted_permissions_only() {
    let author = peer(&[]).await;
    let user = peer(&[&author]).await;
    let wasm = wat::parse_str(
        r#"(module (import "alternet" "now_ms" (func $now (result i64)))
            (func (export "run") (result i32) (i64.gt_s (call $now) (i64.const 0))))"#,
    )
    .unwrap();
    let dir = site(&[
        ("app.json", br#"{"name":"Clock","capabilities":["clock"]}"#),
        ("app.wasm", &wasm),
    ]);
    let options = PublishOptions::default();
    author.client.publish(dir.path(), options).await.unwrap();
    let id = author.client.author();
    assert_eq!(user.client.app(id).await.unwrap().name, "Clock");
    assert!(user.client.run_app(id, Vec::new()).await.is_err());
    user.client
        .set_app_permissions(id, [Capability::Clock])
        .unwrap();
    let output = user.client.run_app(id, Vec::new()).await.unwrap();
    assert_eq!(output.status, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn new_versions_replace_old_blocks_and_the_directory_is_locked() {
    let dir = tempfile::tempdir().unwrap();
    let client = Client::open(config(dir.path()), None).unwrap();
    assert!(Client::open(config(dir.path()), None).is_err());
    let v1 = site(&[("a.bin", &[1; 500_000])]);
    let v2 = site(&[("a.bin", &[2; 1000])]);
    let options = PublishOptions::default();
    let first = client.publish(v1.path(), options.clone()).await.unwrap();
    let second = client.publish(v2.path(), options).await.unwrap();
    assert_eq!((first.site.version, second.site.version), (1, 2));
    // Both chunks of the first version are half a megabyte in total.
    assert!(client.collect_garbage().await.unwrap() > 200_000);
    let id = client.author();
    assert!(client.read(id, "/a.bin", 1 << 20).await.is_ok());
    drop(client);
    let client = Client::open(config(dir.path()), None).unwrap();
    assert_eq!(client.author(), id);
    assert_eq!(client.own_site().unwrap().record.sequence, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn tor_mode_never_falls_back_to_direct_connections() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(dir.path());
    config.privacy = Privacy::Tor;
    // Nothing listens there.
    config.tor_proxy = "127.0.0.1:1".into();
    let client = Client::open(config, None).unwrap();
    assert!(client.go_online().await.is_err());
    assert!(client.node().is_err());
}

/// AlterChat and other libp2p programs are found by the same local discovery.
#[tokio::test(flavor = "multi_thread")]
async fn other_programs_are_not_peers() {
    use libp2p::futures::StreamExt;
    use libp2p::{Multiaddr, SwarmBuilder, identify, noise, swarm::SwarmEvent, tcp, yamux};

    let node = peer(&[]).await;
    let target: Multiaddr = address(&node.client).await.parse().unwrap();
    let mut other = SwarmBuilder::with_new_identity()
        .with_tokio()
        .with_tcp(
            tcp::Config::default(),
            noise::Config::new,
            yamux::Config::default,
        )
        .unwrap()
        .with_behaviour(|key| {
            identify::Behaviour::new(identify::Config::new(
                "/alterchat/1.0.0".into(),
                key.public(),
            ))
        })
        .unwrap()
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(60)))
        .build();

    // The second attempt is refused as well.
    for _ in 0..2 {
        other.dial(target.clone()).unwrap();
        let closed = async {
            loop {
                match other.select_next_some().await {
                    SwarmEvent::ConnectionClosed { .. } => break,
                    SwarmEvent::OutgoingConnectionError { error, .. } => panic!("{error}"),
                    _ => {}
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), closed)
            .await
            .expect("the connection stays open");
        let status = node.client.node().unwrap().status().await.unwrap();
        assert!(status.peers.is_empty());
    }

    // Real nodes still connect.
    let _second = peer(&[&node]).await;
    let status = node.client.node().unwrap().status().await.unwrap();
    assert_eq!(status.peers.len(), 1);
}
