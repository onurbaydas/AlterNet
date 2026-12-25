# AlterNet browser

Desktop browser for `alter://` sites. The interface is React and TypeScript (`src/`), the backend is Rust
with Tauri 2 (`src-tauri/`).

## Develop

Needs Node.js 22, the Rust toolchain of this repository and the
[system packages for Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev
```

## Build

```sh
npm run tauri build   # installers, in the target directory
npm run build         # only the interface, in dist/
```

## Demo

The demo runs the interface in an ordinary web browser with simulated data. No network is used.

```sh
npm run build:demo    # static files in dist-demo/, made for the path /AlterNet/
npm run preview:demo
```

## Layout

| Path | Content |
|---|---|
| `src/lib/api.ts` | All backend commands and their types |
| `src/lib/tabs.ts` | Tabs, history and loading of sites |
| `src/components/`, `src/views/` | Window parts and built-in pages |
| `src/i18n/` | English and Turkish texts; a missing key does not compile |
| `src/demo/` | Simulated backend and sample sites, only part of the demo build |

A new backend command needs an entry in `src/lib/api.ts` and in `src/demo/backend.ts`.
