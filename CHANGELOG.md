# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

The first state of the project that builds and works; it will be released as 0.2.0. Nothing written by earlier code is compatible.

### Added

- Signed records as the only values stored in the DHT, bound to their author's address, with protection against older versions
- `alternet` command line tool, `alternet-node` for servers, desktop browser with Turkish and English interface and an online demo
- Encrypted sites, tags, petnames with a web of trust, subnames, discussion boards
- WebAssembly apps with permissions, a computing budget and a memory limit
- Onion routes over two to four relays with encrypted answers; Tor mode without fallback to direct connections
- Links to and from AlterChat: contact of the author, sharing, opening `alter://` addresses
- Tests that run several real nodes, fuzz targets, release, Docker and Pages workflows

### Changed

- Addresses are 56 characters with a version and a checksum
- Only kept sites are served to others; visited ones are not
- Other libp2p programs in the local network, such as AlterChat, are disconnected and no longer counted as peers
- All documentation has been rewritten

### Removed

- Modules that were never connected to anything: governance, sharding, pluggable transports, traffic shaping
