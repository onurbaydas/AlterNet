# Threat model

What AlterNet is meant to protect, against whom, and where that ends. Nobody independent has audited it. Do not rely on it where a mistake would endanger you.

## Protected at every privacy level

| Threat | Protection |
|---|---|
| A node delivers altered pages | Blocks are checked against their hash, manifests against the author's address |
| Somebody publishes under a foreign address | Needs the author's private key |
| A node offers an old version as the newest | Refused if a newer one was seen on this device before |
| Somebody reads the traffic on the way | Connections are encrypted and authenticated (Noise, TLS 1.3) |
| Others ask your node which sites you visited | Only kept sites are served, visited ones are not |
| A page loads trackers or reaches your network | Sandboxed frame and content policy; only the site itself is reachable |
| An app misuses your computer | WebAssembly without system access, permissions, limits on computing and memory |
| Somebody steals the identity file | Encrypted with Argon2id and AES-256-GCM, if you set a password |

## What each level hides

| | `clear` | `padded` | `onion` | `tor` |
|---|:---:|:---:|:---:|:---:|
| Content from an observer of your connection | ✅ | ✅ | ✅ | ✅ |
| Exact message sizes | ✅ rounded | ✅ rounded | ✅ rounded | ✅ rounded |
| When you request something | ❌ | ➖ cover traffic at intervals | ❌ | ❌ |
| Your IP address from the nodes that deliver a site | ❌ | ❌ | ✅ | ✅ |
| Which site you read from the nodes you connect to | ❌ | ❌ | ➖ see below | ➖ they see the request, not your IP address |
| That you use AlterNet from your provider | ❌ | ❌ | ❌ | ➖ it sees Tor |
| Your IP address when publishing or keeping sites | ❌ | ❌ | ❌ | ✅ |

If a level cannot be kept, requests fail. There is no automatic change to a weaker level.

### `padded` (default)

Adds small delays and requests for random blocks. That makes guessing from traffic patterns harder, no more. It does not hide your IP address.

### `onion`

Lookups and downloads go through relays run by anybody. The first knows your IP address but not the request, the last knows the request but not your address.

- Relays that cooperate, or somebody who observes both ends, can connect the two by timing. With few relays in the network this is realistic.
- Whoever runs many relays has a good chance of being chosen for both ends.
- The normal upkeep of the network still connects directly to other nodes. They see that you take part, not what you read.
- **Publishing and keeping sites is not hidden.** Your node announces them under its own IP address.

### `tor`

Every connection goes through Tor. Your permanent node key identifies you towards nodes you contact, so requests from different sessions can be linked with each other and with your published site. The general limits of Tor apply.

## Not protected

- **Publishing is public and permanent.** Whoever has a copy can keep it. A new version or giving up a site does not remove it there.
- **Names, sizes and structure of encrypted sites** are visible, also title, description and tags. Everybody can try passphrases offline; choose a long one.
- **Reachability.** Nodes can refuse to answer, and many nodes under one control can hide records in the DHT or show a first-time reader an outdated version.
- **Tags** can be used by everyone for everything. They say nothing about quality.
- **Shared names and trust lists** are public, including whom you trust.
- **Boards you follow** are announced with your IP address (`clear`, `padded`, `onion`).
- **Updates.** The desktop browser asks GitHub for a new version when it starts, in `clear` and `padded` mode only. GitHub sees your IP address.
- **Contacts.** An AlterChat invite in a site connects both identities publicly.
- **Your own computer.** Malware or somebody with access to your unlocked account can read everything. The cache and the list of newest known versions show which sites were visited; `alternet clean` or the settings remove them.
- **Scripts of pages** can recognise your browser by its properties and use security holes of the web view. They can be switched off and are off by default in Tor mode.
- **Loss of the key.** Without `identity.key` the address is lost. There is no way to withdraw a stolen key.
- **Quantum computers.** Signatures and key exchange use elliptic curves.

## Reporting

See [SECURITY.md](SECURITY.md).
