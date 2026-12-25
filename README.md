<p align="center"><img src="docs/brand/logo.svg" alt="AlterNet logo" width="112" height="112"></p>

<h1 align="center">AlterNet</h1>

<p align="center"><strong>Publish and read websites without a server.</strong><br>
A peer-to-peer network with a desktop browser, a command line tool and a node for servers.</p>

<p align="center">English · <a href="docs/i18n/README.tr.md">Türkçe</a></p>

<p align="center">
  <a href="https://github.com/onurbaydas/AlterNet/actions/workflows/ci.yml"><img src="https://github.com/onurbaydas/AlterNet/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL_3.0-blue.svg" alt="License: AGPL-3.0"></a>
  <img src="https://img.shields.io/badge/Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-333" alt="Linux, macOS and Windows">
  <img src="https://img.shields.io/badge/Rust-1.96-b7410e?logo=rust&logoColor=white" alt="Rust 1.96">
</p>

<p align="center">
  <a href="https://onurbaydas.github.io/AlterNet/"><b>▶ Live demo</b></a> ·
  <a href="#install">Install</a> ·
  <a href="docs/features.md">All features</a> ·
  <a href="THREAT_MODEL.md">What it protects, and what not</a> ·
  <a href="#contribute">Contribute</a>
</p>

<table align="center">
<tr><td align="center"><h3>0</h3></td><td align="center"><h3>0</h3></td><td align="center"><h3>3</h3></td><td align="center"><h3>4</h3></td><td align="center"><h3>2</h3></td></tr>
<tr><td align="center"><sub>servers to rent</sub></td><td align="center"><sub>accounts</sub></td><td align="center"><sub>programs: browser, CLI, node</sub></td><td align="center"><sub>privacy levels</sub></td><td align="center"><sub>UI languages</sub></td></tr>
</table>

<p align="center"><img src="docs/screenshots/site.png" alt="The AlterNet browser showing a site and its details" width="100%"></p>

You publish a folder. AlterNet signs it with your key, splits it into blocks and gives you an `alter://` address. Everybody who has the address can open the site, and everybody who keeps a copy serves it too, so it stays reachable while your computer is off.

> **Status: 0.2, early.** Publishing, reading, keeping sites, names, tags, boards, apps, onion relaying and encrypted sites work and are covered by tests that run several real nodes. There has been **no independent security audit**, there are **no public entry nodes** yet, and formats may still change. On a local network nodes find each other by themselves; over the internet you need the address of at least one node, for example [your own](bootstrap/README.md).

## Try it

| | |
|---|---|
| **Just look** | Click through the [online demo](https://onurbaydas.github.io/AlterNet/): simulated data, nothing to install. |
| **Two computers, one network** | On the first: `alternet publish ./my-site`. On the second: `alternet cat alter://…`, or open the address in the browser. |
| **One computer** | Follow [Two nodes on one machine](#two-nodes-on-one-machine). |

## How it compares

| | **AlterNet** | Ordinary hosting | Tor onion service | IPFS |
|---|:---:|:---:|:---:|:---:|
| Works without a server that is always on | ✅ if others keep a copy | ❌ | ❌ | ✅ if others keep a copy |
| Address belongs to a key, not a registrar | ✅ | ❌ | ✅ | ➖ through IPNS |
| Pages are kept from loading anything elsewhere | ✅ in the browser | ❌ | ❌ | ❌ |
| Hides the reader's IP address | ➖ in onion and Tor mode | ❌ | ✅ | ❌ |
| Server-side code, logins, databases | ❌ static sites and local apps | ✅ | ✅ | ❌ |
| Mature and widely used | ❌ | ✅ | ✅ | ✅ |

## Highlights

<table>
<tr>
<td width="50%" valign="top">
<h3>Publish a folder</h3>
Choose a folder, add a title and tags, done. Updates keep the same address and carry a higher version number; readers do not fall back to a version older than one they have seen. Hidden files such as <code>.env</code> are left out.
<br><br><img src="docs/screenshots/publish.png" alt="Publishing a site">
</td>
<td width="50%" valign="top">
<h3>Names you choose</h3>
Give addresses names that are valid for you, use the names of people you trust, and hand out subnames such as <code>docs.alice</code>. There is no global registry.
<br><br><img src="docs/screenshots/names.png" alt="Names and trusted people">
</td>
</tr>
<tr>
<td valign="top">
<h3>Boards</h3>
Discussion threads that live on the devices of their readers. Every post is signed. Hiding somebody is your decision and affects only you.
<br><br><img src="docs/screenshots/boards.png" alt="A discussion board">
</td>
<td valign="top">
<h3>Discover</h3>
Sites are found by tag. The answers come from the nodes that keep the sites, and each one is checked against its author's signature.
<br><br><img src="docs/screenshots/discover.png" alt="Search by tag">
</td>
</tr>
<tr>
<td valign="top">
<h3>Apps in a sandbox</h3>
A site can contain a WebAssembly program. It runs with a computing and memory budget and gets the clock, storage or other sites only if you allow it. See <a href="docs/APPS.md">docs/APPS.md</a>.
<br><br><img src="docs/screenshots/app.png" alt="An app asking for permission">
</td>
<td valign="top">
<h3>Four privacy levels</h3>
From encrypted connections to onion relays and Tor. If a level cannot be kept, AlterNet stops instead of quietly using a weaker one. <a href="THREAT_MODEL.md">The threat model</a> lists what each level does not hide.
<br><br><img src="docs/screenshots/settings.png" alt="Privacy settings">
</td>
</tr>
</table>

<details>
<summary><b>More screenshots</b></summary>

| | |
|---|---|
| ![Start page](docs/screenshots/start.png) | ![Light theme](docs/screenshots/start.light.png) |
| ![Turkish start page](docs/screenshots/start.tr.png) | ![Turkish site view](docs/screenshots/site.tr.png) |

<sub>Taken from the <a href="https://onurbaydas.github.io/AlterNet/">online demo</a>; sites and people are made up.</sub>
</details>

## Together with AlterChat

[AlterChat](https://github.com/onurbaydas/AlterChat) is the messenger next to this browser. The two programs are independent and connected only by links:

- Add your AlterChat invite when publishing, and readers get a **Message the author** button.
- **Share in AlterChat** hands a site to a conversation. You still press send yourself.
- `alter://` links in AlterChat messages appear as cards and open here.

Neither starts the other without a click. Details: [docs/ALTERCHAT.md](docs/ALTERCHAT.md).

## How it works

```mermaid
flowchart LR
  folder["Your folder"] -- "split, hash" --> blocks["Blocks<br/>named by BLAKE3 hash"]
  blocks --> manifest["Manifest<br/>root, title, version<br/>signed with your key"]
  manifest -- "stored under your address" --> dht[("DHT<br/>spread over the nodes")]
  reader["Reader"] -- "1 · newest manifest?" --> dht
  reader -- "2 · who keeps the site?" --> dht
  reader -- "3 · blocks, each one checked" --> you["You"]
  reader -- "3 · blocks, each one checked" --> keeper["Anyone who keeps a copy"]
```

- **The address is the key.** `alter://` plus 56 characters: an Ed25519 public key with a checksum against typing mistakes.
- **Nothing is trusted on arrival.** Manifests are checked against the address, blocks against their hash. A dishonest node can refuse to answer but cannot change a page.
- **Reading is not serving.** Only sites you decided to keep are served to others. Otherwise anyone could ask your node which sites you visited.
- **Pages stay inside their site.** The browser shows them in a sandboxed frame whose policy forbids the ordinary web.

More in [ARCHITECTURE.md](ARCHITECTURE.md).

## Install

Ready-made packages appear on the [releases page](https://github.com/onurbaydas/AlterNet/releases) once the first version is published. Until then, build from source.

<details open>
<summary><b>Command line tool and node</b></summary>

Needs [Rust](https://rustup.rs) and a C compiler; the right Rust version is fetched automatically.

```sh
git clone https://github.com/onurbaydas/AlterNet && cd AlterNet
cargo install --locked --path alternet-cli     # alternet
cargo install --locked --path alternet-node    # alternet-node
```
</details>

<details>
<summary><b>Desktop browser</b></summary>

Needs Node.js 22 and, on Linux, the WebKitGTK development files:

```sh
# Debian / Ubuntu
sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
```

```sh
cd alternet-browser
npm ci
npm run tauri build    # installers are written to target/release/bundle
```
</details>

<details>
<summary><b>Node in Docker</b></summary>

```sh
docker compose up -d --build
docker compose logs     # shows the node id
```

For a server with systemd, see [bootstrap/README.md](bootstrap/README.md).
</details>

## Command line

```sh
alternet id                                     # your address
alternet publish ./my-site --tag blog           # publish and stay online
alternet publish ./my-site --encrypt            # readable only with a passphrase
alternet cat alter://…/notes.txt                # print one page
alternet fetch alter://… ./copy                 # download a site
alternet pin alter://…                          # keep it and serve it to others
alternet name set alice alter://…               # then: alternet cat alice
alternet search blog
alternet board post general "Hello"
```

`--peer <address>` names a node to connect to, `--privacy tor` selects the privacy level, `--json` prints machine-readable results. `alternet help` lists everything. A data directory can be used by one program at a time.

### Two nodes on one machine

```sh
alternet-node --data-dir /tmp/node --port 4001
# note the "node id" it prints
alternet --data-dir /tmp/a --peer /ip4/127.0.0.1/tcp/4001/p2p/<node id> publish ./my-site
# in another terminal, with the address printed above
alternet --data-dir /tmp/b --peer /ip4/127.0.0.1/tcp/4001/p2p/<node id> cat alter://…
```

### Settings

Settings are read from `config.toml` in the data directory (`~/.alternet`), then from `ALTERNET_*` environment variables, then from the command line. [bootstrap/config.example.toml](bootstrap/config.example.toml) explains the keys.

**Back up `~/.alternet/identity.key`.** It is your address. Nobody can restore it for you. `alternet id --set-password` protects the file with a password.

## Documentation

| | |
|---|---|
| [Features](docs/features.md) | Everything it can do, and what is missing |
| [Architecture](ARCHITECTURE.md) | Formats, protocols and code structure |
| [Threat model](THREAT_MODEL.md) | What is protected against whom |
| [Apps](docs/APPS.md) | Writing WebAssembly apps |
| [AlterChat](docs/ALTERCHAT.md) | How the two programs work together |
| [Running a node](bootstrap/README.md) | Installation on a server |
| [Security](SECURITY.md) | Reporting a vulnerability |

## Contribute

Bug reports, translations and pull requests are welcome; [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build and test. The most useful things right now are trying AlterNet between different networks and reporting what fails, and reviewing the cryptography and the network code.

## License

[AGPL-3.0](LICENSE). `libp2p-community-tor` is a modified copy of a separate project under the MIT license; its notices are in that directory.
