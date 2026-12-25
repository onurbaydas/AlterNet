# Working with AlterChat

[AlterChat](https://github.com/onurbaydas/AlterChat) is a peer-to-peer messenger. AlterNet and AlterChat are separate programs with separate identities and networks. They exchange links through the operating system and nothing else: no shared files, no local server, no shared keys. Neither starts the other without a click.

| Link | Opened by | Purpose |
|---|---|---|
| `alter://<address>[/path]` | AlterNet | open a site |
| `alterchat://connect?…` | AlterChat | add the author as a contact |
| `alterchat://share?text=…` | AlterChat | put text into a message box |

AlterChat documents its side in [docs/ALTERNET.md](https://github.com/onurbaydas/AlterChat/blob/main/docs/ALTERNET.md).

## Being reachable as an author

Copy your invite link in AlterChat and enter it when publishing, in the browser or with `alternet publish --contact 'alterchat://connect?…'`. Readers then see **Message the author in AlterChat**.

The link becomes part of the signed manifest, so it is public. It contains your AlterChat peer id and possibly network addresses, and it connects your site with your AlterChat identity. Leave it out if the two should stay apart.

AlterNet accepts only links that begin with `alterchat://connect?`, have at most 2048 characters and consist of printable ASCII without quotes, angle brackets, backquotes or backslashes. A manifest with anything else is rejected.

## Sharing a site

**Share in AlterChat** opens `alterchat://share?text=<title and address>`. AlterChat asks for the conversation and places the text in its message box; you send it yourself.

## Opening links

The installers register `alter://`. An AppImage registers it when it starts. A link clicked elsewhere opens in the running browser window. Links that are not valid addresses are dropped.

AlterChat only turns complete addresses into cards, never names such as `alter://alice`: names are private to each person and could lead somewhere else for the recipient.

## Address format

Both programs implement this format; the test vector is part of both test suites.

`alter://` is followed by 56 characters of lowercase base32 (RFC 4648, no padding). They encode 35 bytes: the version byte `0x01`, the 32 byte Ed25519 public key, and a 2 byte checksum. The checksum is the beginning of the BLAKE3 hash of the first 33 bytes in derive-key mode with the context `alternet address checksum v1`.

```text
key      d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a
address  alter://ahlvvgabqkyqvn6vjp7nhslea45a5yls6pnkmizfv4bbu2hxa5irvzej
```

## Privacy

- Privacy settings are separate. Tor mode in one program does not affect the other.
- Showing a link causes no network traffic in either program.
- Links are passed as program arguments. Other programs of the same user may see them for a moment.
