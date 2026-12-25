# Running a public node

`alternet-node` is AlterNet without a user interface. On a server with a public
address it helps others in three ways:

- it answers lookups, so new users can find their first contacts;
- it relays connections and onion packets for users behind routers;
- it keeps the sites online that you choose with `--pin`.

It has no authority over the network. An operator sees the IP addresses of the
nodes that connect and, for direct requests, what they ask for. See
[THREAT_MODEL.md](../THREAT_MODEL.md).

There are no public nodes run by the project. Everyone who should use yours has
to add its address (see [below](#address-of-the-node)).

## Requirements

- Linux on x86_64 or aarch64, with systemd or Docker
- a public IP address
- port **4001, TCP and UDP**, open in the firewall of the server *and* of the
  provider (security group). TCP alone works, but loses QUIC.

With `ufw`: `sudo ufw allow 4001`. With `firewalld`:
`sudo firewall-cmd --permanent --add-port=4001/tcp --add-port=4001/udp && sudo firewall-cmd --reload`.

## Installing with systemd

From a release:

```bash
curl -fsSLO https://raw.githubusercontent.com/onurbaydas/AlterNet/main/bootstrap/install.sh
sudo bash install.sh
```

From source, as long as there is no release or for another architecture (needs
[Rust](https://rustup.rs), a C compiler, CMake, Perl, pkg-config and the OpenSSL
headers):

```bash
sudo apt-get install -y build-essential cmake git libssl-dev perl pkg-config
git clone https://github.com/onurbaydas/AlterNet
sudo AlterNet/bootstrap/install.sh --from-source
```

The script checks the download against `SHA256SUMS`, installs
`/usr/local/bin/alternet-node`, creates the user `alternet`, the configuration
`/etc/alternet/config.toml` and the service `alternet-node`, and starts it.

Many cloud servers do not see their own public address (1:1 NAT). Pass it on the
first run, otherwise others cannot be relayed through the node:

```bash
sudo bash install.sh --external-ip 203.0.113.5
```

Useful commands:

```bash
systemctl status alternet-node
journalctl -u alternet-node -f
sudo systemctl restart alternet-node      # after changing the configuration
```

## Installing with Docker

```bash
git clone https://github.com/onurbaydas/AlterNet && cd AlterNet
echo 'ALTERNET_EXTERNAL_ADDRESSES=/ip4/203.0.113.5/tcp/4001,/ip4/203.0.113.5/udp/4001/quic-v1' > .env
docker compose up -d
docker compose logs -f
```

A container never sees the public address, so it always has to be given. Compose
builds the image itself if it cannot download one. Published images are for
x86_64.

## Configuration

All settings are explained in [config.example.toml](config.example.toml).
Environment variables override the file, options of the command line override
both.

| Variable | Setting |
| --- | --- |
| `ALTERNET_DATA_DIR` | directory for the identity and stored sites |
| `ALTERNET_PORT` | `port` |
| `ALTERNET_QUOTA` | `quota` |
| `ALTERNET_BOOTSTRAP` | `bootstrap`, separated by commas |
| `ALTERNET_EXTERNAL_ADDRESSES` | `external_addresses`, separated by commas |
| `ALTERNET_PRIVACY` | `privacy` |
| `ALTERNET_TOR_PROXY` | `tor_proxy` |
| `ALTERNET_MDNS`, `ALTERNET_UPNP` | `mdns`, `upnp` |
| `ALTERNET_RELAY` | `relay` |
| `ALTERNET_DHT_SERVER` | `dht_server` |
| `ALTERNET_PASSWORD_FILE` | file containing the password of the identity |
| `RUST_LOG` | detail of the log: `error`, `warn`, `info`, `debug` |

### Keeping sites online

`--pin` can be repeated. With systemd, run `sudo systemctl edit alternet-node`
and enter:

```ini
[Service]
ExecStart=
ExecStart=/usr/local/bin/alternet-node --config /etc/alternet/config.toml --pin alter://<address>
```

With Docker, add `command: ["--pin", "alter://<address>"]` to the service.

### Protecting the identity with a password

The password has to be set before the first start; the identity is then created
encrypted. This protects backups, not a server that somebody has broken into.
With systemd, store the password in a file only root can read, then run
`sudo systemctl edit alternet-node` and enter:

```ini
[Service]
LoadCredential=password:/etc/alternet/password
Environment=ALTERNET_PASSWORD_FILE=/run/credentials/alternet-node.service/password
```

`install.sh` starts the service at once. To encrypt the identity of a new node
afterwards, stop the service, delete `/var/lib/alternet/identity.key` and start
it again. The node then has a new address.

## Address of the node

The log shows the id of the node after every start:

```text
INFO node id 12D3KooW...
```

Together with the public address it forms the addresses others need:

```text
/ip4/<public address>/tcp/4001/p2p/<node id>
/ip4/<public address>/udp/4001/quic-v1/p2p/<node id>
```

Users add one of them to `bootstrap` in their `config.toml` or to
`ALTERNET_BOOTSTRAP`. To check from another computer that the port is open:
`nc -vz <public address> 4001`. Once somebody has connected, the log contains
`reachable at`.

## Backup

Only one file cannot be recreated: `identity.key` in the data directory. It
determines the id of the node; whoever has it can pretend to be the node. Keep
the copy secret.

```bash
sudo install -m 0600 /var/lib/alternet/identity.key /root/alternet-identity.key
```

With Docker:

```bash
docker compose cp alternet-node:/var/lib/alternet/identity.key .
```

To restore it, stop the node, put the file back (owner `alternet`, mode `0600`)
and start the node.

## Updating

| Installation | Command |
| --- | --- |
| Release | `sudo bash install.sh` (or `--version v0.2.1`) |
| Source | `git pull`, then `sudo bootstrap/install.sh --from-source` |
| Docker, published image | `docker compose pull && docker compose up -d` |
| Docker, own image | `git pull`, then `docker compose up -d --build` |

The configuration and the data are kept. Changes are listed in
[CHANGELOG.md](../CHANGELOG.md).

## Removing

```bash
sudo systemctl disable --now alternet-node
sudo rm /etc/systemd/system/alternet-node.service /usr/local/bin/alternet-node
sudo rm -r /etc/alternet /var/lib/alternet   # deletes the identity as well
sudo userdel alternet
```
