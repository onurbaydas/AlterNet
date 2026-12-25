//! `alternet-node`: an AlterNet node for a server.
//!
//! It answers DHT lookups, relays connections and onion packets for others and
//! keeps chosen sites online.

use alternet_core::{Client, Config, Privacy, util};
use anyhow::{Context, Result, bail};
use clap::Parser;
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_PORT: u16 = 4001;
const HEARTBEAT: Duration = Duration::from_secs(20);

#[derive(Parser)]
#[command(name = "alternet-node", version, about = "AlterNet node for servers", long_about = None)]
struct Args {
    /// Configuration file [default: config.toml in the data directory]
    #[arg(long)]
    config: Option<PathBuf>,
    /// Directory for the identity and stored sites [default: ~/.alternet]
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// TCP and UDP port [default: 4001]
    #[arg(long)]
    port: Option<u16>,
    /// Site to keep online; can be repeated
    #[arg(long = "pin", value_name = "ADDRESS")]
    pins: Vec<String>,
    /// Do not relay connections and onion packets for others
    #[arg(long)]
    no_relay: bool,
    /// Exit successfully if a node is running with this data directory
    #[arg(long)]
    healthcheck: bool,
}

fn configure(args: &Args) -> Result<Config> {
    let mut config = Config::load(args.config.as_deref(), args.data_dir.as_deref())?;
    if let Some(port) = args.port {
        config.port = port;
    } else if config.port == 0 {
        config.port = DEFAULT_PORT;
    }
    // A server helps others unless told not to.
    if args.no_relay {
        config.relay = Some(false);
    }
    config.relay.get_or_insert(true);
    if config.privacy != Privacy::Tor {
        config.dht_server.get_or_insert(true);
    }
    Ok(config)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    alternet_core::init_tracing("info,libp2p_kad=error");
    let config = configure(&args)?;
    let heartbeat = config.data_dir.join("heartbeat");
    if args.healthcheck {
        return check_heartbeat(&heartbeat);
    }

    let password = match std::env::var_os("ALTERNET_PASSWORD_FILE") {
        Some(file) => {
            let file = PathBuf::from(file);
            let text =
                std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
            Some(text.trim_end_matches(['\r', '\n']).to_string())
        }
        None => std::env::var("ALTERNET_PASSWORD").ok(),
    };
    let client = Client::open(config, password.as_deref())?;
    client.go_online().await?;
    let node = client.node()?;
    tracing::info!("node id {}", node.peer_id());
    tracing::info!("address {}", client.author().uri());

    let pinning = client.clone();
    tokio::spawn(async move {
        for address in args.pins {
            pin(&pinning, &address).await;
        }
    });

    let mut tick = tokio::time::interval(HEARTBEAT);
    let stop = shutdown();
    tokio::pin!(stop);
    loop {
        tokio::select! {
            result = &mut stop => {
                result?;
                break;
            }
            _ = tick.tick() => {
                // Fails once the network task has ended, so the check notices.
                let status = node.status().await?;
                tracing::debug!("{} peers", status.peers.len());
                util::write_atomic(&heartbeat, util::now_secs().to_string().as_bytes())?;
            }
        }
    }
    let _ = std::fs::remove_file(&heartbeat);
    tracing::info!("stopped");
    Ok(())
}

/// Keeps trying: other nodes may only appear later.
async fn pin(client: &Client, address: &str) {
    let mut wait = Duration::from_secs(5);
    loop {
        let result = async {
            let author = client.resolve(address).await?.author;
            client.pin(author).await
        };
        match result.await {
            Ok(site) => {
                tracing::info!("keeping {}", site.author.uri());
                return;
            }
            Err(alternet_core::AlterNetError::InvalidAddress(_)) => {
                tracing::error!("not an address: {address}");
                return;
            }
            Err(e) => tracing::warn!("cannot keep {address} yet: {e}"),
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(Duration::from_secs(600));
    }
}

fn check_heartbeat(path: &std::path::Path) -> Result<()> {
    let last: u64 = std::fs::read_to_string(path)
        .context("no node is running")?
        .trim()
        .parse()
        .context("the heartbeat file is damaged")?;
    if util::now_secs().saturating_sub(last) > HEARTBEAT.as_secs() * 3 {
        bail!("the node does not respond");
    }
    Ok(())
}

#[cfg(unix)]
async fn shutdown() -> Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result?,
        _ = terminate.recv() => {}
    }
    Ok(())
}

#[cfg(not(unix))]
async fn shutdown() -> Result<()> {
    tokio::signal::ctrl_c().await?;
    Ok(())
}
