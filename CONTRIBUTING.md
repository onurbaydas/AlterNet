# Contributing

Bug reports, fixes, tests and documentation are welcome. For larger changes,
open an issue first so the approach can be discussed before you write the code.
Vulnerabilities are reported privately, see [SECURITY.md](SECURITY.md).

## Setup

- Rust: the version in `rust-toolchain.toml` is installed by `rustup` on first
  use.
- Node.js 22 and the
  [prerequisites of Tauri 2](https://v2.tauri.app/start/prerequisites/), for the
  desktop browser.
- CMake and Perl, to compile native dependencies.

```bash
git clone https://github.com/onurbaydas/AlterNet
cd AlterNet
(cd alternet-browser && npm ci && npm run build)
cargo test --workspace
```

The desktop crate embeds the built interface, so the `npm` step has to come
first. Without the Tauri prerequisites, work on the other crates only:

```bash
cargo test -p alternet-core -p alternet-cli -p alternet-node
```

Start the desktop browser with `npm run tauri dev` in `alternet-browser`.

## Layout

| Directory | Content |
| --- | --- |
| `alternet-core` | library: content, records, names, network, apps |
| `alternet-cli` | command line tool `alternet` |
| `alternet-node` | server program `alternet-node` |
| `alternet-browser` | desktop browser: React interface, Rust part in `src-tauri` |
| `libp2p-community-tor` | copy of the Tor transport, adapted to this project |
| `bootstrap` | installation of a server node |
| `fuzz` | fuzz targets |
| `scripts` | checks and the version script |

[ARCHITECTURE.md](ARCHITECTURE.md) explains how the parts work together.

## Before a pull request

CI runs these checks on Linux, Windows and macOS:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_invokes.py
python3 scripts/check_tauri_versions.py
```

Keep a pull request to one subject. Describe what changes and why, and how you
tested it. Add an entry to the `[Unreleased]` section of
[CHANGELOG.md](CHANGELOG.md) if users will notice the change.

## Rules for the code

- Data from other nodes, sites and apps is hostile. Check its size before
  decoding it and its signature or hash before using it. It must not be able to
  cause a panic.
- Checks that protect the user belong in Rust, not only in the interface.
- A change to stored files, records or messages needs a new format or protocol
  version and a note in the changelog.
- A new kind of data that other nodes can observe has to be described in
  [THREAT_MODEL.md](THREAT_MODEL.md).
- New behaviour and fixed bugs come with a test. Tests must not need the
  internet.

## Fuzzing

The fuzz targets cover everything that parses data from others. They need a
nightly toolchain and `cargo install cargo-fuzz`:

```bash
cp Cargo.lock fuzz/Cargo.lock
cargo +nightly fuzz run fuzz_record -- -max_total_time=60
```

`cargo +nightly fuzz list` shows all targets. CI runs each of them once a week.

## License

Contributions are published under the [license of the project](LICENSE),
AGPL-3.0-only.
