# Architecture

## Overview

| Directory | Content |
|---|---|
| `alternet-core` | Library with all formats, storage and networking |
| `alternet-cli` | `alternet`, the command line tool |
| `alternet-node` | `alternet-node`, for servers |
| `alternet-browser` | Desktop browser: React in `src`, Tauri backend in `src-tauri` |
| `libp2p-community-tor` | Modified copy of a libp2p transport for the embedded Tor client |
| `bootstrap` | Installation of a node on a server |
| `fuzz` | Fuzz targets for everything that parses foreign data |

All three programs use `alternet_core::Client`. It works offline after `Client::open` and starts the node with `Client::go_online`.

| Module of `alternet-core` | Task |
|---|---|
| `identity`, `crypto` | keys, addresses, encryption, the identity file |
| `types`, `content` | blocks, import, export, reading paths |
| `record` | signed records in the DHT |
| `library` | kept sites, newest known versions, what is served |
| `names` | address parsing, petnames, trust |
| `board` | posts and their merging |
| `exchange`, `onion` | messages between nodes, onion packets |
| `network` | libp2p swarm, DHT, relaying, privacy levels |
| `apps` | WebAssembly host |
| `client` | everything above combined |

Structures are encoded as CBOR. Decoding fails if bytes are left over.

## Identity and address

An identity is an Ed25519 key. The same key identifies the node in the network and signs the site. The address is described in [docs/ALTERCHAT.md](docs/ALTERCHAT.md#address-format). Signatures cover a domain string besides the message, so a signature for one purpose is not valid for another.

`identity.key` holds the key, optionally encrypted with AES-256-GCM under a key derived from the password with Argon2id (64 MiB, 3 passes).

## Content

A block is named by its BLAKE3 hash (`Cid`). There are three kinds:

- **Leaf**: up to 256 KiB of file data, encrypted if the site is encrypted
- **File**: links to the parts of a larger file, up to 4096 per block
- **Directory**: names, sizes and links

A block has at most 1 MiB. Decoding a directory refuses names that could leave the directory when written to disk on any supported system. Depth, number of entries and number of blocks per site are limited.

Encrypted sites use a key derived with Argon2id from the passphrase and a random salt in the manifest. Only leaves are encrypted.

## Records

The DHT is untrusted storage. Every value is a `SignedRecord`:

```text
kind · author · topic · sequence · issued_at · payload · signature
```

Its key is a BLAKE3 hash of kind, author and topic. A node can therefore check without further information whether a record belongs under a key, and nobody but the author can place one there. Nodes verify before storing and keep the highest sequence number. Records have at most 32 KiB and expire after 48 hours unless renewed.

| Kind | Payload |
|---|---|
| `Manifest` | root block, title, description, tags, contact, salt |
| `Names`, `Trust` | shared petnames and trusted addresses |
| `Zone` | target of one subname, which is the topic |
| `RelayKey` | X25519 key of a node that relays onion packets |

Who offers a site, a tag, a board or onion relaying is announced through provider entries of the DHT. These are hints: whatever a provider delivers is verified.

## Opening a site

1. Resolve names to an address, if necessary: own names, then names shared by trusted people, then those of the people they trust.
2. Fetch the newest manifest from the DHT and look up the providers at the same time.
3. Compare the manifest with the newest one known locally. An older one is ignored.
4. Request the needed blocks from the providers and compare each with its hash.

Blocks received this way are cached. A node serves a block to others only if it belongs to a kept site.

## Exchange protocol

`/alternet/exchange/2.0.0` is a request-response protocol. Requests ask for a block, a manifest, manifests with a tag or unknown posts of a board, or deliver posts or an onion packet. Messages are padded to multiples of 1 KiB, above 16 KiB to multiples of 16 KiB. The number of requests served at the same time is limited in total and per peer.

## Onion routes

A route consists of two to four relays. The packet has one layer per relay, each encrypted to the relay's X25519 key with a fresh key pair. A layer contains the next relay or, for the last one, the request, and a symmetric key for the way back. Packets are padded to the same size on every link. The last relay performs the request: a DHT lookup or a request to a node. Every relay encrypts the answer with its key, and the sender removes the layers. The sender verifies the result as always.

## Network

libp2p with TCP and QUIC, Kademlia (`/alternet/kad/2.0.0`), identify, mDNS, UPnP, circuit relay v2 and hole punching. A node answers DHT lookups if it is configured to, if no entry nodes are configured, or as soon as it is known to be reachable from outside. A node that is not reachable keeps reservations with up to two relays.

In Tor mode the only transport is Tor. mDNS, UPnP, QUIC, hole punching and serving as a relay are off. With the embedded client the node offers an onion service; with an external daemon it is not reachable for others.

## Boards

A board is a set of signed posts. Merging is a union, so nodes with the same posts have the same board. The id of a post is a hash over its content and must begin with 16 zero bits, which costs the author some milliseconds. Nodes store and serve only boards they follow.

## Browser

Sites are shown in an `iframe` with `sandbox="allow-scripts allow-forms"`. The backend answers `alter://` requests of the web view and adds a content security policy to every response that allows only the site's own origin. The sandbox gives pages an origin that has no access to the user interface or its commands. A small script added to each page reports navigation and clicked links with `postMessage`; the interface treats these messages as untrusted. Links to the ordinary web are opened in the system's browser after a question.

On Linux and Windows release builds the web view additionally uses a proxy address that does not exist, so nothing can leave past the policy.

## Data directory

```text
identity.key       key, optionally encrypted
config.toml        settings
blocks/            block store
library            kept sites and newest known manifests
names              petnames, trust, subnames
boards/            followed boards
app-permissions, app-storage/
peers              nodes to reconnect to
tor/               state of the embedded Tor client
lock               prevents use by two programs
```

Files are readable only for their owner and replaced atomically. A damaged file is reported, not replaced by an empty one.
