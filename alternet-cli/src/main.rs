//! `alternet`: publish and read AlterNet sites from the command line.

mod commands;
mod output;

use alternet_core::{Client, Config, Privacy, identity};
use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "alternet", version, about = "Publish and read websites on AlterNet, a peer-to-peer network", long_about = None)]
struct Cli {
    #[command(flatten)]
    options: Options,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Options {
    /// Directory for the identity, stored sites and lists [default: ~/.alternet]
    #[arg(long, global = true, env = "ALTERNET_DATA_DIR")]
    data_dir: Option<PathBuf>,
    /// Configuration file [default: config.toml in the data directory]
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    /// Privacy level: clear, padded, onion or tor
    #[arg(long, global = true)]
    privacy: Option<Privacy>,
    /// Address of a node to connect to; can be repeated
    #[arg(long = "peer", global = true, value_name = "MULTIADDR")]
    peers: Vec<String>,
    /// TCP and UDP port to listen on
    #[arg(long, global = true)]
    port: Option<u16>,
    /// Do not look for nodes on the local network
    #[arg(long, global = true)]
    no_mdns: bool,
    /// Print results as JSON
    #[arg(long, global = true)]
    json: bool,
    /// Show what the node is doing
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Show your address, or change the password protecting your identity
    Id {
        /// Ask for a new password; an empty one removes the protection
        #[arg(long)]
        set_password: bool,
    },
    /// Publish a directory or file as your site
    Publish(PublishArgs),
    /// Show title, version and tags of a site
    Info { address: String },
    /// Print one page of a site
    Cat {
        address: String,
        #[command(flatten)]
        passphrase: Passphrase,
    },
    /// Download a complete site into a new directory
    Fetch {
        address: String,
        directory: PathBuf,
        #[command(flatten)]
        passphrase: Passphrase,
    },
    /// Keep a copy of a site and serve it to others
    Pin {
        address: String,
        /// Exit after downloading instead of serving the site
        #[arg(long)]
        once: bool,
    },
    /// Stop keeping a site
    Unpin { address: String },
    /// List the sites kept on this device
    Pins,
    /// Stay online and serve the sites kept on this device
    Serve,
    /// Find sites by tag
    Search { tag: String },
    /// Names for addresses
    #[command(subcommand)]
    Name(NameCommand),
    /// People whose shared names you use
    #[command(subcommand)]
    Trust(TrustCommand),
    /// Discussion boards
    #[command(subcommand)]
    Board(BoardCommand),
    /// WebAssembly apps published as sites
    #[command(subcommand)]
    App(AppCommand),
    /// Show connections and storage use
    Status,
    /// Delete cached pages and the list of visited sites
    Clean,
}

#[derive(Args)]
struct PublishArgs {
    path: PathBuf,
    /// Title [default: taken from index.html]
    #[arg(long, default_value = "")]
    title: String,
    #[arg(long, default_value = "")]
    description: String,
    /// Tag under which the site can be found; can be repeated
    #[arg(long = "tag")]
    tags: Vec<String>,
    /// AlterChat invite link for contacting you (alterchat://connect?…)
    #[arg(long)]
    contact: Option<String>,
    /// Ask for a passphrase and encrypt the files with it. File names and
    /// sizes stay visible.
    #[arg(long)]
    encrypt: bool,
    /// Exit as soon as another node has the address, instead of serving the site
    #[arg(long)]
    once: bool,
}

#[derive(Args)]
struct Passphrase {
    /// File containing the passphrase of an encrypted site [default: ask]
    #[arg(long, value_name = "FILE")]
    passphrase_file: Option<PathBuf>,
}

#[derive(Subcommand)]
enum NameCommand {
    /// Give an address a name of your own
    Set { name: String, address: String },
    /// Remove a name
    Rm { name: String },
    /// List your names and subnames
    List,
    /// Show which address a name leads to
    Resolve { name: String },
    /// Publish your names and the people you trust, so that others can use them
    Share {
        #[arg(value_parser = clap::builder::BoolishValueParser::new(), action = clap::ArgAction::Set)]
        on: bool,
    },
    /// Hand a subname of your address to another address
    Delegate {
        subname: String,
        /// Omit to withdraw the subname
        address: Option<String>,
    },
}

#[derive(Subcommand)]
enum TrustCommand {
    /// Use names shared by this address
    Add {
        address: String,
    },
    /// Stop using them
    Rm {
        address: String,
    },
    List,
}

#[derive(Subcommand)]
enum BoardCommand {
    /// Show the posts of a board
    Show {
        board: String,
    },
    /// Write to a board
    Post {
        board: String,
        message: String,
        #[arg(long, default_value = "")]
        title: String,
        /// Id of the post to reply to
        #[arg(long)]
        reply_to: Option<String>,
    },
    /// Keep a board on this device and pass it on to others
    Follow {
        board: String,
    },
    Unfollow {
        board: String,
    },
    List,
}

#[derive(Subcommand)]
enum AppCommand {
    /// Show what an app does and which permissions it wants
    Info { address: String },
    /// Run an app
    Run {
        address: String,
        /// Text handed to the app
        #[arg(default_value = "")]
        input: String,
        /// Permission to grant from now on: clock, storage or network
        #[arg(long = "allow")]
        allow: Vec<alternet_core::apps::Capability>,
    },
}

/// Reads the identity password without showing it, from `ALTERNET_PASSWORD_FILE`,
/// `ALTERNET_PASSWORD` or the terminal.
fn identity_password(config: &Config) -> Result<Option<String>> {
    if let Some(file) = std::env::var_os("ALTERNET_PASSWORD_FILE") {
        return read_secret(&PathBuf::from(file)).map(Some);
    }
    if let Ok(password) = std::env::var("ALTERNET_PASSWORD") {
        return Ok(Some(password));
    }
    let path = config.identity_path();
    if path.exists() && identity::is_encrypted(&path)? {
        return Ok(Some(ask("Identity password: ")?));
    }
    Ok(None)
}

fn read_secret(file: &std::path::Path) -> Result<String> {
    let text = std::fs::read_to_string(file).with_context(|| file.display().to_string())?;
    Ok(text.trim_end_matches(['\r', '\n']).to_string())
}

fn ask(prompt: &str) -> Result<String> {
    rpassword::prompt_password(prompt).context("cannot read the password from the terminal")
}

fn ask_new(prompt: &str) -> Result<String> {
    let password = ask(prompt)?;
    if ask("Repeat: ")? != password {
        bail!("the entries differ");
    }
    Ok(password)
}

struct App {
    client: Client,
    json: bool,
}

impl App {
    /// Connects and waits a moment for the first node.
    async fn online(&self) -> Result<&Client> {
        self.client.go_online().await?;
        let config = self.client.config();
        let patience = if config.privacy == Privacy::Tor {
            120
        } else {
            6
        };
        let node = self.client.node()?;
        if node.wait_connected(Duration::from_secs(patience)).await? {
            // Protocols and addresses are exchanged right after connecting.
            tokio::time::sleep(Duration::from_millis(400)).await;
        } else {
            eprintln!(
                "No other node found. Name one with --peer or `bootstrap` in {}.",
                config.data_dir.join("config.toml").display()
            );
        }
        Ok(&self.client)
    }
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    alternet_core::init_tracing(if cli.options.verbose { "info" } else { "error" });
    match run(cli).await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    let Options {
        data_dir,
        config,
        privacy,
        peers,
        port,
        no_mdns,
        json,
        verbose: _,
    } = cli.options;
    let mut config = Config::load(config.as_deref(), data_dir.as_deref())?;
    if let Some(privacy) = privacy {
        config.privacy = privacy;
    }
    if let Some(port) = port {
        config.port = port;
    }
    config.mdns &= !no_mdns;
    config.bootstrap.extend(peers);

    let password = identity_password(&config)?;
    let client = Client::open(config, password.as_deref())?;
    commands::run(&App { client, json }, cli.command).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn switches_take_words() {
        let cli = Cli::try_parse_from(["alternet", "name", "share", "on"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Name(NameCommand::Share { on: true })
        ));
        assert!(Cli::try_parse_from(["alternet", "--privacy", "nope", "pins"]).is_err());
    }
}
