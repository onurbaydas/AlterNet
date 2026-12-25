# Features

## Publishing

- Publish a folder or a single file; the address stays the same for every version
- Title (taken from `index.html` if empty), description, up to 10 tags, optional AlterChat contact
- Optional encryption with a passphrase (Argon2id, AES-256-GCM). File names and sizes stay visible
- Hidden files and symbolic links are skipped
- Identical content is stored and transferred once, except in encrypted sites
- One site per identity. For several sites use several data directories and connect them with subnames

## Reading

- Desktop browser with tabs, bookmarks, light and dark theme, Turkish and English
- Loads only the blocks a page needs; whole sites can be downloaded
- The newest version seen wins, also after a restart. If nobody can deliver a new version yet, a kept older one is shown
- Folders without `index.html` are listed
- Scripts can be switched off; they are off by default in Tor mode

## Keeping sites

- Keep any site and serve it to others; new versions are fetched automatically
- Storage limit with automatic removal of cached pages. Kept sites are not removed
- Visited but not kept sites are cached, not served

## Names and discovery

- Names of your own; names shared by people you trust and by those they trust
- If trusted people disagree about a name, AlterNet asks for the full address instead of choosing
- Subnames of your address for other addresses
- Search by exact tag. There is no full text search

## Boards

- Threads with replies, signed posts, a small proof of work against flooding
- Up to 2000 posts and 4 MiB per board, 200 posts per author; the oldest are dropped first
- Hide authors on your device. There are no moderators and no global deletion

## Apps

- WebAssembly programs with granted permissions, see [APPS.md](APPS.md)

## Network

- TCP and QUIC, encrypted with Noise or TLS 1.3
- Finds nodes on the local network (mDNS), remembers known nodes, uses configured entry nodes
- Behind a router: port forwarding through UPnP, relays, and direct connections by hole punching
- Privacy levels `clear`, `padded`, `onion`, `tor`, described in the [threat model](../THREAT_MODEL.md)
- Embedded Tor client, or an external Tor daemon through `tor_proxy`

## Programs

- `alternet`: command line tool with JSON output
- `alternet-node`: for servers; relays, answers lookups, keeps chosen sites online; Docker image and systemd unit
- AlterNet browser for Linux, macOS and Windows

## Not available

- Public entry nodes operated by this project
- Mobile apps
- Dynamic server-side content, forms that reach the author, payments
- Withdrawing something from people who already have a copy
- An independent security audit
