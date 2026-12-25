#!/usr/bin/env bash
# Installs alternet-node as a systemd service. Running it again updates the
# program and keeps the configuration and the data. See bootstrap/README.md.
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: install.sh [options]        (as root)

  --version TAG       release to install, such as v0.2.0 [default: latest]
  --from-source       build the checkout this script is in, instead of
                      downloading a release (needs Rust)
  --external-ip IP    public address of this server, if it is behind NAT
  --port PORT         TCP and UDP port [default: 4001]
  --help              show this text

--external-ip and --port only apply when no configuration exists yet.
EOF
}

REPO=https://github.com/onurbaydas/AlterNet
SERVICE=alternet-node
BINARY=/usr/local/bin/alternet-node
CONFIG=/etc/alternet/config.toml
DATA_DIR=/var/lib/alternet

log() { printf '==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

# Set by download_release or build_from_source: the directory of the unit and
# the example configuration, and the program itself.
source_dir=
new_binary=

download_release() {
    local arch name base expected file
    case "$(uname -m)" in
        x86_64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) die "no package for $(uname -m); use --from-source" ;;
    esac
    command -v curl >/dev/null || die "curl is required"
    name="alternet-linux-$arch"
    base="$REPO/releases/latest/download"
    [ "$version" = latest ] || base="$REPO/releases/download/$version"
    log "Downloading $name.tar.gz ($version)"
    for file in "$name.tar.gz" SHA256SUMS; do
        curl -fsSL --proto '=https' --retry 3 -o "$tmp/$file" "$base/$file" ||
            die "cannot download $base/$file; if there is no release, use --from-source"
    done
    expected=$(awk -v file="$name.tar.gz" '$2 == file { print $1 }' "$tmp/SHA256SUMS")
    [ -n "$expected" ] || die "SHA256SUMS does not list $name.tar.gz"
    (cd "$tmp" && echo "$expected  $name.tar.gz" | sha256sum -c --quiet -) || die "wrong checksum"
    tar -xzf "$tmp/$name.tar.gz" -C "$tmp" --no-same-owner
    source_dir="$tmp/$name"
    new_binary="$source_dir/alternet-node"
}

build_from_source() {
    local root builder
    root=$(cd "$(dirname "${BASH_SOURCE[0]:-.}")/.." && pwd)
    [ -f "$root/alternet-node/Cargo.toml" ] ||
        die "--from-source has to be run from a checkout of $REPO"
    # Compiling does not need root. A login shell finds the Rust installation
    # of the user who called sudo.
    builder=${SUDO_USER:-root}
    log "Building alternet-node as $builder; this takes several minutes"
    runuser -l "$builder" -c "cd $(printf %q "$root") && cargo build --release --locked --target-dir target -p alternet-node" ||
        die "the build failed (is Rust installed for $builder? https://rustup.rs)"
    source_dir="$root/bootstrap"
    new_binary="$root/target/release/alternet-node"
}

write_config() {
    local family=ip4 base
    sed "s/^port = .*/port = $port/" "$source_dir/config.example.toml" >"$tmp/config.toml"
    if [ -n "$external_ip" ]; then
        [[ "$external_ip" != *:* ]] || family=ip6
        base="/$family/$external_ip"
        sed -i "s|^# external_addresses = .*|external_addresses = [\"$base/tcp/$port\", \"$base/udp/$port/quic-v1\"]|" \
            "$tmp/config.toml"
    fi
    install -m 0640 -o root -g alternet "$tmp/config.toml" "$CONFIG"
}

healthy() {
    runuser -u alternet -- env ALTERNET_DATA_DIR="$DATA_DIR" \
        "$BINARY" --config "$CONFIG" --healthcheck >/dev/null 2>&1
}

# The whole script is read before anything runs, so an interrupted download
# (curl … | bash) cannot execute half of it.
main() {
    version=latest
    external_ip=
    port=4001
    local from_source=false
    while [ $# -gt 0 ]; do
        case "$1" in
            --from-source) from_source=true ;;
            --help | -h)
                usage
                exit 0
                ;;
            --version | --external-ip | --port)
                [ $# -ge 2 ] || die "$1 needs a value"
                case "$1" in
                    --version) version=$2 ;;
                    --external-ip) external_ip=$2 ;;
                    --port) port=$2 ;;
                esac
                shift
                ;;
            *) die "unknown option $1 (see --help)" ;;
        esac
        shift
    done

    [[ "$version" == latest || "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] ||
        die "not a version: $version (example: v0.2.0)"
    if ! [[ "$port" =~ ^[1-9][0-9]{0,4}$ ]] || [ "$port" -gt 65535 ]; then
        die "not a port: $port"
    fi
    [[ "$external_ip" =~ ^[0-9A-Fa-f.:]*$ ]] || die "not an IP address: $external_ip"
    [ "$(id -u)" -eq 0 ] || die "run this script as root"
    command -v systemctl >/dev/null || die "systemd is required"

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT

    if [ "$from_source" = true ]; then
        build_from_source
    else
        download_release
    fi
    "$new_binary" --version >/dev/null || die "the program does not run on this system"

    log "Installing files"
    if ! getent passwd alternet >/dev/null; then
        useradd --system --user-group --no-create-home --home-dir "$DATA_DIR" \
            --shell /usr/sbin/nologin alternet
    fi
    install -m 0755 "$new_binary" "$BINARY"
    install -m 0644 "$source_dir/alternet-node.service" "/etc/systemd/system/$SERVICE.service"
    install -d -m 0750 -o root -g alternet "$(dirname "$CONFIG")"
    if [ -e "$CONFIG" ]; then
        log "Keeping $CONFIG"
        if [ -n "$external_ip" ] || [ "$port" != 4001 ]; then
            warn "--external-ip and --port were ignored; edit $CONFIG instead"
        fi
    else
        write_config
    fi

    log "Starting the service"
    systemctl daemon-reload
    systemctl enable --quiet "$SERVICE"
    # A heartbeat left by the previous process must not count as success.
    systemctl stop "$SERVICE"
    rm -f "$DATA_DIR/heartbeat"
    systemctl start "$SERVICE"
    local node_id
    for _ in $(seq 60); do
        if healthy; then break; fi
        sleep 1
    done
    healthy || die "the node did not start; see: journalctl -u $SERVICE"

    node_id=$(journalctl -u "$SERVICE" -o cat --no-pager |
        grep -o 'node id [0-9A-Za-z]*' | tail -n 1 | cut -d' ' -f3 || true)
    echo
    log "The node is running. Node id: ${node_id:-see journalctl -u $SERVICE}"
    echo "Open its port for TCP and UDP in the firewall of this server and of your provider."
    echo "Log: journalctl -u $SERVICE -f"
}

main "$@"
