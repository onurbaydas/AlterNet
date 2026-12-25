//! Commands offered to the user interface.

use crate::protocol::frame_url;
use crate::state::{self, AppState, State, UiError, UiResult, lock};
use alternet_core::apps::Capability;
use alternet_core::client::{Client, PublishOptions, Published, SiteInfo};
use alternet_core::{AlterNetError, Author, Config, Privacy, apps, config, util};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Shared<'a> = tauri::State<'a, State>;

fn parse(address: &str) -> UiResult<Author> {
    Ok(address.parse::<Author>()?)
}

fn name_of(client: &Client, author: &Author) -> Option<String> {
    client.with_names(|n| n.name_of(author).map(str::to_string))
}

// --- Start and settings ----------------------------------------------------

#[tauri::command]
pub fn app_state(state: Shared<'_>) -> AppState {
    state.status()
}

#[tauri::command]
pub async fn start(app: AppHandle, password: Option<String>) -> UiResult<AppState> {
    state::start(&app, password).await
}

#[tauri::command]
pub async fn set_identity_password(state: Shared<'_>, password: Option<String>) -> UiResult<()> {
    let client = state.client()?;
    tauri::async_runtime::spawn_blocking(move || client.set_password(password.as_deref()))
        .await
        .map_err(|e| UiError::new("io", e.to_string()))??;
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    privacy: Privacy,
    port: u16,
    quota: String,
    bootstrap: Vec<String>,
    mdns: bool,
    upnp: bool,
    tor_proxy: String,
}

fn stored_config() -> Config {
    Config::load(None, None).unwrap_or_default()
}

#[tauri::command]
pub fn get_settings() -> Settings {
    let config = stored_config();
    Settings {
        privacy: config.privacy,
        port: config.port,
        quota: config.quota,
        bootstrap: config.bootstrap,
        mdns: config.mdns,
        upnp: config.upnp,
        tor_proxy: config.tor_proxy,
    }
}

#[tauri::command]
pub fn save_settings(settings: Settings) -> UiResult<()> {
    let config = Config {
        privacy: settings.privacy,
        port: settings.port,
        quota: settings.quota.trim().to_string(),
        bootstrap: settings
            .bootstrap
            .into_iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect(),
        mdns: settings.mdns,
        upnp: settings.upnp,
        tor_proxy: settings.tor_proxy.trim().to_string(),
        ..stored_config()
    };
    config.validate()?;
    let text = toml::to_string_pretty(&config).map_err(|e| UiError::new("io", e.to_string()))?;
    util::create_private_dir(&config.data_dir)?;
    util::write_atomic(&config.data_dir.join(config::FILE_NAME), text.as_bytes())?;
    Ok(())
}

#[tauri::command]
pub async fn clear_history(state: Shared<'_>) -> UiResult<u64> {
    Ok(state.client()?.clear_history().await?)
}

// --- Network ---------------------------------------------------------------

#[derive(Serialize)]
pub struct PeerView {
    id: String,
    address: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkStatus {
    peers: Vec<PeerView>,
    listening: Vec<String>,
    external: Vec<String>,
    dht_server: bool,
    used: u64,
    quota: u64,
    pins: usize,
}

#[tauri::command]
pub async fn network_status(state: Shared<'_>) -> UiResult<NetworkStatus> {
    let client = state.client()?;
    let id = client.node()?.peer_id();
    let overview = client.overview().await?;
    let network = overview.network.unwrap_or_default();
    // Complete addresses, ready to be given to somebody else.
    let full = |addrs: Vec<alternet_core::libp2p::Multiaddr>| {
        addrs
            .into_iter()
            .map(|a| a.clone().with_p2p(id).unwrap_or(a).to_string())
            .collect()
    };
    Ok(NetworkStatus {
        peers: network
            .peers
            .into_iter()
            .map(|(peer, address)| PeerView {
                id: peer.to_string(),
                address: address.to_string(),
            })
            .collect(),
        listening: full(network.listening),
        external: full(network.external),
        dht_server: network.dht_server,
        used: overview.used,
        quota: overview.quota,
        pins: overview.pins,
    })
}

#[tauri::command]
pub async fn connect_peer(state: Shared<'_>, address: String) -> UiResult<String> {
    let address = address
        .trim()
        .parse()
        .map_err(|_| UiError::new("invalid", "not a node address"))?;
    Ok(state.client()?.node()?.dial(address).await?.to_string())
}

// --- Reading ---------------------------------------------------------------

#[derive(Serialize)]
pub struct Person {
    address: String,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    site: SiteInfo,
    path: String,
    name: Option<String>,
    via: Option<Person>,
    pinned: bool,
    own: bool,
    unlocked: bool,
    frame_url: String,
    is_app: bool,
}

#[tauri::command]
pub async fn open_address(state: Shared<'_>, address: String, fresh: bool) -> UiResult<Opened> {
    let client = state.client()?;
    let resolved = client.resolve(&address).await?;
    let author = resolved.author;
    if fresh {
        client.expire(&author);
    }
    let site = client.site(author).await?;
    let unlocked = client.is_unlocked(&site);
    let is_app = unlocked && client.app(author).await.is_ok();
    Ok(Opened {
        name: name_of(&client, &author),
        via: resolved.via.map(|via| Person {
            address: via.host(),
            name: name_of(&client, &via),
        }),
        pinned: client.is_pinned(&author),
        own: author == client.author(),
        unlocked,
        frame_url: frame_url(&author, &resolved.path),
        is_app,
        path: resolved.path,
        site: site.info(),
    })
}

#[tauri::command]
pub async fn unlock_site(state: Shared<'_>, address: String, passphrase: String) -> UiResult<()> {
    Ok(state
        .client()?
        .unlock(parse(&address)?, &passphrase)
        .await?)
}

#[tauri::command]
pub fn set_scripts(state: Shared<'_>, enabled: bool) {
    state.scripts.store(enabled, Ordering::Relaxed);
}

/// Shows a dialog without blocking the thread that runs other commands.
async fn choose(app: AppHandle, directory: bool) -> UiResult<Option<PathBuf>> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file();
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        if directory {
            dialog.blocking_pick_folder()
        } else {
            dialog.blocking_pick_file()
        }
    })
    .await
    .map_err(|e| UiError::new("io", e.to_string()))?;
    picked
        .map(|p| p.into_path().map_err(|e| UiError::new("io", e.to_string())))
        .transpose()
}

#[tauri::command]
pub async fn pick_path(app: AppHandle, directory: bool) -> UiResult<Option<String>> {
    let path = choose(app, directory).await?;
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

/// Saves a site into a new folder inside the one the user chooses.
#[tauri::command]
pub async fn download_site(
    app: AppHandle,
    state: Shared<'_>,
    address: String,
) -> UiResult<Option<String>> {
    let client = state.client()?;
    let author = parse(&address)?;
    let Some(folder) = choose(app, true).await? else {
        return Ok(None);
    };
    let name = name_of(&client, &author).unwrap_or_else(|| author.host()[..12].to_string());
    let free = std::iter::once(name.clone())
        .chain((2..1000).map(|n| format!("{name}-{n}")))
        .map(|name| folder.join(name))
        .find(|path| !path.exists())
        .ok_or_else(|| UiError::new("io", "no free folder name"))?;
    client.download(author, &free).await?;
    Ok(Some(free.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn search_tag(state: Shared<'_>, tag: String) -> UiResult<Vec<SiteInfo>> {
    Ok(state.client()?.search(&tag).await?)
}

// --- Publishing and keeping ------------------------------------------------

#[tauri::command]
pub async fn publish_site(
    state: Shared<'_>,
    path: String,
    title: String,
    description: String,
    tags: Vec<String>,
    contact: Option<String>,
    passphrase: Option<String>,
) -> UiResult<Published> {
    let options = PublishOptions {
        title,
        description,
        tags,
        contact,
        passphrase,
    };
    Ok(state
        .client()?
        .publish(&PathBuf::from(path), options)
        .await?)
}

#[tauri::command]
pub fn own_site(state: Shared<'_>) -> UiResult<Option<SiteInfo>> {
    Ok(state.client()?.own_site().map(|s| s.info()))
}

#[derive(Serialize)]
pub struct PinView {
    site: SiteInfo,
    blocks: usize,
    own: bool,
}

#[tauri::command]
pub fn list_pins(state: Shared<'_>) -> UiResult<Vec<PinView>> {
    let client = state.client()?;
    let own = client.author();
    Ok(client
        .pins()
        .into_iter()
        .map(|(site, blocks)| PinView {
            own: site.author == own,
            site: site.info(),
            blocks,
        })
        .collect())
}

#[tauri::command]
pub async fn pin_site(state: Shared<'_>, address: String) -> UiResult<()> {
    state.client()?.pin(parse(&address)?).await?;
    Ok(())
}

#[tauri::command]
pub async fn unpin_site(state: Shared<'_>, address: String) -> UiResult<()> {
    state.client()?.unpin(parse(&address)?).await?;
    Ok(())
}

// --- Names -----------------------------------------------------------------

#[derive(Serialize)]
pub struct NameEntry {
    name: String,
    address: Option<String>,
}

#[derive(Serialize)]
pub struct NamesView {
    names: Vec<NameEntry>,
    trusted: Vec<Person>,
    zones: Vec<NameEntry>,
    shared: bool,
}

#[tauri::command]
pub fn get_names(state: Shared<'_>) -> UiResult<NamesView> {
    Ok(state.client()?.with_names(|book| NamesView {
        names: book
            .names()
            .iter()
            .map(|(name, author)| NameEntry {
                name: name.clone(),
                address: Some(author.host()),
            })
            .collect(),
        trusted: book
            .trusted()
            .iter()
            .map(|author| Person {
                address: author.host(),
                name: book.name_of(author).map(str::to_string),
            })
            .collect(),
        zones: book
            .zones()
            .iter()
            .map(|(name, target)| NameEntry {
                name: name.clone(),
                address: target.map(|a| a.host()),
            })
            .collect(),
        shared: book.is_shared(),
    }))
}

#[tauri::command]
pub async fn set_name(state: Shared<'_>, name: String, address: String) -> UiResult<()> {
    let client = state.client()?;
    let author = client.resolve(&address).await?.author;
    Ok(client.edit_names(|n| n.set_name(name.trim(), author))?)
}

#[tauri::command]
pub async fn remove_name(state: Shared<'_>, name: String) -> UiResult<()> {
    state.client()?.edit_names(|n| n.remove_name(&name))?;
    Ok(())
}

#[tauri::command]
pub async fn set_trusted(state: Shared<'_>, address: String, trusted: bool) -> UiResult<()> {
    let client = state.client()?;
    let author = client.resolve(&address).await?.author;
    if author == client.author() {
        return Err(UiError::new("invalid", "this is your own address"));
    }
    Ok(client.edit_names(|n| n.set_trusted(author, trusted))?)
}

#[tauri::command]
pub async fn set_zone(state: Shared<'_>, name: String, address: Option<String>) -> UiResult<()> {
    let client = state.client()?;
    let target = match address {
        Some(address) => Some(client.resolve(&address).await?.author),
        None => None,
    };
    Ok(client.edit_names(|n| n.set_zone(name.trim(), target))?)
}

#[tauri::command]
pub async fn set_names_shared(state: Shared<'_>, shared: bool) -> UiResult<()> {
    Ok(state.client()?.edit_names(|n| n.set_shared(shared))?)
}

// --- Boards ----------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostView {
    id: String,
    parent: Option<String>,
    author: String,
    author_name: Option<String>,
    own: bool,
    title: String,
    body: String,
    created_at: u64,
}

#[tauri::command]
pub fn followed_boards(state: Shared<'_>) -> UiResult<Vec<String>> {
    Ok(state.client()?.followed_boards())
}

#[tauri::command]
pub async fn follow_board(state: Shared<'_>, name: String) -> UiResult<()> {
    Ok(state.client()?.follow_board(name.trim()).await?)
}

#[tauri::command]
pub async fn unfollow_board(state: Shared<'_>, name: String) -> UiResult<()> {
    state.client()?.unfollow_board(&name).await?;
    Ok(())
}

#[tauri::command]
pub async fn load_board(state: Shared<'_>, name: String) -> UiResult<Vec<PostView>> {
    let client = state.client()?;
    let board = client.board(&name).await?;
    Ok(board
        .posts()
        .map(|(id, post)| PostView {
            id: id.to_string(),
            parent: post.parent.map(|p| p.to_string()),
            author: post.author.host(),
            author_name: name_of(&client, &post.author),
            own: post.author == client.author(),
            title: post.title.clone(),
            body: post.body.clone(),
            created_at: post.created_at,
        })
        .collect())
}

#[derive(Serialize)]
pub struct Posted {
    id: String,
    received: usize,
}

#[tauri::command]
pub async fn post_to_board(
    state: Shared<'_>,
    board: String,
    parent: Option<String>,
    title: String,
    body: String,
) -> UiResult<Posted> {
    let parent = parent.map(|p| p.parse()).transpose()?;
    let (id, received) = state.client()?.post(&board, parent, &title, &body).await?;
    Ok(Posted {
        id: id.to_string(),
        received,
    })
}

#[tauri::command]
pub async fn hide_author(state: Shared<'_>, address: String, hidden: bool) -> UiResult<()> {
    Ok(state.client()?.hide_author(parse(&address)?, hidden)?)
}

// --- Apps ------------------------------------------------------------------

#[derive(Serialize)]
pub struct AppView {
    name: String,
    version: String,
    description: String,
    capabilities: Vec<Capability>,
    granted: Vec<Capability>,
}

#[tauri::command]
pub async fn app_info(state: Shared<'_>, address: String) -> UiResult<AppView> {
    let client = state.client()?;
    let author = parse(&address)?;
    let manifest = client.app(author).await?;
    Ok(AppView {
        name: manifest.name,
        version: manifest.version,
        description: manifest.description,
        capabilities: manifest.capabilities,
        granted: client.app_permissions(&author).into_iter().collect(),
    })
}

#[tauri::command]
pub async fn set_app_permissions(
    state: Shared<'_>,
    address: String,
    capabilities: Vec<Capability>,
) -> UiResult<()> {
    Ok(state
        .client()?
        .set_app_permissions(parse(&address)?, capabilities)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    status: i32,
    output: String,
    log: Vec<String>,
    fuel_used: u64,
}

#[tauri::command]
pub async fn run_app(state: Shared<'_>, address: String, input: String) -> UiResult<RunView> {
    let client = state.client()?;
    let apps::RunOutput {
        status,
        output,
        log,
        fuel_used,
        ..
    } = client.run_app(parse(&address)?, input.into_bytes()).await?;
    Ok(RunView {
        status,
        output: String::from_utf8_lossy(&output).into_owned(),
        log,
        fuel_used,
    })
}

// --- Links -----------------------------------------------------------------

/// Hands a link to the operating system. The user interface asks first.
#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> UiResult<()> {
    let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
    let harmless = !url.chars().any(|c| c.is_control() || c.is_whitespace());
    if !harmless || !["http", "https", "mailto", "alterchat"].contains(&scheme.as_str()) {
        return Err(UiError::new("invalid", "this kind of link is not opened"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| UiError::new("io", e.to_string()))
}

#[tauri::command]
pub fn take_pending_link(state: Shared<'_>) -> Option<String> {
    lock(&state.pending_link).take()
}

/// Whether a link from another program may be handed to the user interface.
pub fn is_alter_link(url: &str) -> bool {
    url.len() <= 4096
        && !matches!(
            alternet_core::names::Address::parse(url),
            Err(AlterNetError::InvalidAddress(_))
        )
}
