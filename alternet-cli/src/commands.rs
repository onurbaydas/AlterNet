//! What each subcommand does.

use crate::output::{age, clean, site, size};
use crate::{
    App, AppCommand, BoardCommand, Command, NameCommand, Passphrase, PublishArgs, TrustCommand,
};
use alternet_core::client::{Client, Page, PublishOptions};
use alternet_core::{AlterNetError, Author, identity};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Largest page printed by `cat`.
const CAT_LIMIT: u64 = 256 * 1024 * 1024;

pub async fn run(app: &App, command: Command) -> Result<()> {
    match command {
        Command::Id { set_password } => id(app, set_password),
        Command::Publish(args) => publish(app, args).await,
        Command::Info { address } => {
            let client = app.online().await?;
            let info = client
                .site(resolve(client, &address).await?.0)
                .await?
                .info();
            if app.json {
                return print_json(&info);
            }
            site(&info);
            Ok(())
        }
        Command::Cat {
            address,
            passphrase,
        } => cat(app, &address, passphrase).await,
        Command::Fetch {
            address,
            directory,
            passphrase,
        } => fetch(app, &address, directory, passphrase).await,
        Command::Pin { address, once } => {
            let client = app.online().await?;
            let (author, _) = resolve(client, &address).await?;
            let info = client.pin(author).await?.info();
            if app.json {
                print_json(&info)?;
            } else {
                site(&info);
                println!("Kept on this device.");
            }
            if once { Ok(()) } else { serve(client).await }
        }
        Command::Unpin { address } => {
            let author = local_or_online(app, &address).await?;
            if !app.client.unpin(author).await? {
                bail!("this site is not kept here");
            }
            println!("Removed.");
            Ok(())
        }
        Command::Pins => pins(app),
        Command::Serve => {
            let client = app.online().await?;
            serve(client).await
        }
        Command::Search { tag } => {
            let found = app.online().await?.search(&tag).await?;
            if app.json {
                return print_json(&found);
            }
            if found.is_empty() {
                println!("Nothing found.");
            }
            found.iter().for_each(site);
            Ok(())
        }
        Command::Name(command) => name(app, command).await,
        Command::Trust(command) => trust(app, command).await,
        Command::Board(command) => board(app, command).await,
        Command::App(command) => wasm_app(app, command).await,
        Command::Status => status(app).await,
        Command::Clean => {
            let freed = app.client.clear_history().await?;
            println!("Freed {}.", size(freed));
            Ok(())
        }
    }
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

async fn resolve(client: &Client, address: &str) -> Result<(Author, String)> {
    let resolved = client.resolve(address).await?;
    if let Some(via) = resolved.via {
        eprintln!(
            "The name comes from {}: {}",
            client
                .with_names(|n| n.name_of(&via).map(str::to_string))
                .unwrap_or_else(|| via.host()),
            resolved.author.uri()
        );
    }
    Ok((resolved.author, resolved.path))
}

/// Resolves without a connection if possible.
async fn local_or_online(app: &App, address: &str) -> Result<Author> {
    match app.client.resolve(address).await {
        Ok(resolved) => Ok(resolved.author),
        Err(AlterNetError::Network(_)) => Ok(resolve(app.online().await?, address).await?.0),
        Err(e) => Err(e.into()),
    }
}

/// Stays online until interrupted.
async fn serve(client: &Client) -> Result<()> {
    eprintln!("Online. Press Ctrl+C to stop.");
    let node = client.node()?;
    for addr in node.status().await?.listening {
        eprintln!("  {addr}/p2p/{}", node.peer_id());
    }
    tokio::signal::ctrl_c().await?;
    Ok(())
}

fn id(app: &App, set_password: bool) -> Result<()> {
    let path = app.client.config().identity_path();
    if set_password {
        let password = crate::ask_new("New password (empty: none): ")?;
        let password = Some(password.as_str()).filter(|p| !p.is_empty());
        app.client.set_password(password)?;
        println!(
            "Password {}.",
            if password.is_some() { "set" } else { "removed" }
        );
        return Ok(());
    }
    let encrypted = identity::is_encrypted(&path)?;
    let uri = app.client.author().uri();
    if app.json {
        return print_json(&json!({ "uri": uri, "file": path, "encrypted": encrypted }));
    }
    println!("{uri}");
    eprintln!(
        "Identity file: {}{}\nWhoever has this file can publish under your address. Keep a copy: without it the address is lost.",
        path.display(),
        if encrypted {
            " (password protected)"
        } else {
            ""
        }
    );
    Ok(())
}

async fn publish(app: &App, args: PublishArgs) -> Result<()> {
    let passphrase = match std::env::var("ALTERNET_PASSPHRASE") {
        _ if !args.encrypt => None,
        Ok(passphrase) => Some(passphrase),
        Err(_) => Some(crate::ask_new("Passphrase for the site: ")?),
    };
    if passphrase.as_deref() == Some("") {
        bail!("the passphrase is empty");
    }
    let client = app.online().await?;
    let options = PublishOptions {
        title: args.title,
        description: args.description,
        tags: args.tags,
        contact: args.contact,
        passphrase,
    };
    let published = client.publish(&args.path, options).await?;
    if app.json {
        print_json(&published)?;
    } else {
        site(&published.site);
        println!("  {} files, {}", published.files, size(published.bytes));
    }
    if args.once {
        if !published.announced {
            bail!("no other node has received the address; the site is only stored here");
        }
        return Ok(());
    }
    eprintln!("The site is reachable while this program runs or somebody else keeps a copy.");
    serve(client).await
}

async fn unlock(client: &Client, author: Author, passphrase: Passphrase) -> Result<()> {
    if !client.site(author).await?.is_encrypted() {
        return Ok(());
    }
    let passphrase = match (
        passphrase.passphrase_file,
        std::env::var("ALTERNET_PASSPHRASE"),
    ) {
        (Some(file), _) => crate::read_secret(&file)?,
        (None, Ok(passphrase)) => passphrase,
        (None, Err(_)) => crate::ask("Passphrase of the site: ")?,
    };
    match client.unlock(author, &passphrase).await {
        Err(AlterNetError::Crypto(_)) => bail!("wrong passphrase"),
        other => Ok(other?),
    }
}

async fn cat(app: &App, address: &str, passphrase: Passphrase) -> Result<()> {
    let client = app.online().await?;
    let (author, path) = resolve(client, address).await?;
    unlock(client, author, passphrase).await?;
    match client.read(author, &path, CAT_LIMIT).await? {
        Page::File { data, .. } => {
            let mut out = std::io::stdout();
            if out.is_terminal() {
                match String::from_utf8(data) {
                    Ok(text) => out.write_all(clean(&text).as_bytes())?,
                    Err(_) => bail!("not a text file; redirect the output into a file"),
                }
            } else {
                out.write_all(&data)?;
            }
            out.flush()?;
        }
        Page::Directory(entries) => {
            for entry in entries {
                let slash = if entry.is_dir { "/" } else { "" };
                println!("{:>10}  {}{slash}", size(entry.size), clean(&entry.name));
            }
        }
    }
    Ok(())
}

async fn fetch(app: &App, address: &str, dest: PathBuf, passphrase: Passphrase) -> Result<()> {
    let client = app.online().await?;
    let (author, _) = resolve(client, address).await?;
    unlock(client, author, passphrase).await?;
    let info = client.download(author, &dest).await?.info();
    if app.json {
        return print_json(&info);
    }
    site(&info);
    println!("Saved to {}.", dest.display());
    Ok(())
}

fn pins(app: &App) -> Result<()> {
    let pins = app.client.pins();
    if app.json {
        let infos: Vec<_> = pins.iter().map(|(s, _)| s.info()).collect();
        return print_json(&infos);
    }
    if pins.is_empty() {
        println!("No sites are kept here.");
    }
    for (pin, _) in pins {
        site(&pin.info());
    }
    Ok(())
}

async fn name(app: &App, command: NameCommand) -> Result<()> {
    let client = &app.client;
    match command {
        NameCommand::Set { name, address } => {
            let author = local_or_online(app, &address).await?;
            client.edit_names(|n| n.set_name(&name, author))?;
            println!("{name} → {}", author.uri());
        }
        NameCommand::Rm { name } => {
            if !client.edit_names(|n| n.remove_name(&name))? {
                bail!("there is no name `{name}`");
            }
        }
        NameCommand::List => client.with_names(|names| {
            for (name, author) in names.names() {
                println!("{name} → {}", author.uri());
            }
            for (subname, target) in names.zones() {
                if let Some(target) = target {
                    println!("{subname}.{} → {}", client.author().host(), target.uri());
                }
            }
        }),
        NameCommand::Resolve { name } => {
            println!("{}", local_or_online(app, &name).await?.uri());
        }
        NameCommand::Share { on } => {
            client.edit_names(|n| n.set_shared(on))?;
            if on {
                announce(app).await?;
                println!(
                    "Anyone who knows your address can now read your names and whom you trust."
                );
            } else {
                println!(
                    "Not renewed from now on. Lists already published expire within two days."
                );
            }
        }
        NameCommand::Delegate { subname, address } => {
            let target = match address {
                Some(address) => Some(local_or_online(app, &address).await?),
                None => None,
            };
            client.edit_names(|n| n.set_zone(&subname, target))?;
            announce(app).await?;
        }
    }
    Ok(())
}

async fn announce(app: &App) -> Result<()> {
    if !app.online().await?.announce_all().await? {
        eprintln!("No other node has received this yet; it is sent when you are online.");
    }
    Ok(())
}

async fn trust(app: &App, command: TrustCommand) -> Result<()> {
    match command {
        TrustCommand::Add { address } => {
            let author = local_or_online(app, &address).await?;
            app.client.edit_names(|n| n.set_trusted(author, true))?;
        }
        TrustCommand::Rm { address } => {
            let author = local_or_online(app, &address).await?;
            app.client.edit_names(|n| n.set_trusted(author, false))?;
        }
        TrustCommand::List => app.client.with_names(|names| {
            for author in names.trusted() {
                println!("{} {}", author.uri(), names.name_of(author).unwrap_or(""));
            }
        }),
    }
    Ok(())
}

async fn board(app: &App, command: BoardCommand) -> Result<()> {
    match command {
        BoardCommand::Show { board } => {
            let client = app.online().await?;
            let posts = client.board(&board).await?;
            if app.json {
                let posts: Vec<_> = posts
                    .posts()
                    .map(|(id, p)| {
                        json!({
                            "id": id.to_string(),
                            "author": p.author.uri(),
                            "parent": p.parent.map(|c| c.to_string()),
                            "title": p.title,
                            "body": p.body,
                            "created_at": p.created_at,
                        })
                    })
                    .collect();
                return print_json(&posts);
            }
            if posts.is_empty() {
                println!("No posts found.");
            }
            for (id, post) in posts.posts() {
                let name = client.with_names(|n| n.name_of(&post.author).map(str::to_string));
                println!(
                    "{} · {}",
                    name.unwrap_or_else(|| post.author.uri()),
                    age(post.created_at)
                );
                if let Some(parent) = post.parent {
                    println!("in reply to {parent}");
                }
                if !post.title.is_empty() {
                    println!("{}", clean(&post.title));
                }
                println!("{}\nid {id}\n", clean(&post.body));
            }
        }
        BoardCommand::Post {
            board,
            message,
            title,
            reply_to,
        } => {
            let parent = reply_to
                .map(|id| id.parse().context("--reply-to is not a post id"))
                .transpose()?;
            let client = app.online().await?;
            let (id, received) = client.post(&board, parent, &title, &message).await?;
            println!("{id}");
            eprintln!("Other nodes that received it: {received}");
        }
        BoardCommand::Follow { board } => app.client.follow_board(&board).await?,
        BoardCommand::Unfollow { board } => {
            if !app.client.unfollow_board(&board).await? {
                bail!("`{board}` is not followed");
            }
        }
        BoardCommand::List => {
            for board in app.client.followed_boards() {
                println!("{board}");
            }
        }
    }
    Ok(())
}

async fn wasm_app(app: &App, command: AppCommand) -> Result<()> {
    match command {
        AppCommand::Info { address } => {
            let client = app.online().await?;
            let (author, _) = resolve(client, &address).await?;
            let manifest = client.app(author).await?;
            if app.json {
                return print_json(&manifest);
            }
            println!("{} {}", clean(&manifest.name), clean(&manifest.version));
            println!("{}", clean(&manifest.description));
            let granted = client.app_permissions(&author);
            for capability in manifest.capabilities {
                let state = if granted.contains(&capability) {
                    "granted"
                } else {
                    "not granted"
                };
                println!("  {capability}: {state}");
            }
        }
        AppCommand::Run {
            address,
            input,
            allow,
        } => {
            let client = app.online().await?;
            let (author, _) = resolve(client, &address).await?;
            if !allow.is_empty() {
                let granted = client.app_permissions(&author).into_iter().chain(allow);
                client.set_app_permissions(author, granted)?;
            }
            let result = client.run_app(author, input.into_bytes()).await?;
            for line in &result.log {
                eprintln!("{}", clean(line));
            }
            if std::io::stdout().is_terminal() {
                println!("{}", clean(&String::from_utf8_lossy(&result.output)));
            } else {
                std::io::stdout().write_all(&result.output)?;
            }
            if result.status != 0 {
                bail!("the app reported status {}", result.status);
            }
        }
    }
    Ok(())
}

async fn status(app: &App) -> Result<()> {
    let client = app.online().await?;
    // External addresses are confirmed by other nodes a little later.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let overview = client.overview().await?;
    let network = overview.network.unwrap_or_default();
    if app.json {
        return print_json(&json!({
            "uri": client.author().uri(),
            "peer_id": client.node()?.peer_id().to_string(),
            "peers": network.peers.iter().map(|(p, a)| json!({ "id": p.to_string(), "address": a })).collect::<Vec<_>>(),
            "listening": network.listening,
            "external": network.external,
            "dht_server": network.dht_server,
            "used": overview.used,
            "quota": overview.quota,
            "pins": overview.pins,
        }));
    }
    println!("Address    {}", client.author().uri());
    println!("Node id    {}", client.node()?.peer_id());
    println!(
        "Storage    {} of {}, sites kept: {}",
        size(overview.used),
        size(overview.quota),
        overview.pins
    );
    println!(
        "Role       {}",
        if network.dht_server {
            "answers lookups for others"
        } else {
            "client"
        }
    );
    for addr in &network.external {
        println!("Reachable  {addr}");
    }
    for addr in &network.listening {
        println!("Listening  {addr}");
    }
    println!("Peers      {}", network.peers.len());
    for (peer, addr) in &network.peers {
        println!("  {peer}  {addr}");
    }
    Ok(())
}
