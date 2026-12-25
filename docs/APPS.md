# Apps

An app is a site with two extra files at its top level:

- `app.json` describes the app,
- `app.wasm` is a WebAssembly module with one memory and no WASI.

It is published like any other site and may contain ordinary pages as well. Run it in the browser or with `alternet app run <address> [input]`.

## app.json

```json
{
  "name": "Word count",
  "version": "1.0",
  "description": "Counts the words of the input.",
  "entrypoint": "run",
  "capabilities": ["storage"]
}
```

Only `name` is required. `entrypoint` names an exported function of type `() -> i32` and defaults to `run`. A return value of 0 means success.

## Permissions

| Capability | Allows |
|---|---|
| `clock` | reading the current time |
| `storage` | keeping up to 1 MiB on this device between runs |
| `network` | reading pages of other `alter://` sites |

An app gets a capability only if its `app.json` lists it **and** the user has granted it. If the module imports a function without having the capability, it is not started at all. Encrypted sites the user has unlocked cannot be read by other sites' apps.

## Host functions

All functions are imported from the module `alternet`. Pointers refer to the exported memory, which must be called `memory`. Texts are UTF-8.

| Function | Capability | Meaning |
|---|---|---|
| `log(ptr, len)` | | writes a line to the log (at most 100 lines of 1 KiB) |
| `input_len() -> i32` | | size of the input |
| `input_read(ptr, cap) -> i32` | | copies the input, returns the number of bytes |
| `output_write(ptr, len)` | | appends to the output (at most 1 MiB) |
| `site_read(path_ptr, path_len) -> i32` | | reads a file of the app's own site; returns its size or -1 |
| `result_read(ptr, cap) -> i32` | | copies the result of the last `site_read`, `fetch` or `storage_get` |
| `now_ms() -> i64` | `clock` | milliseconds since 1970 |
| `storage_get(key_ptr, key_len) -> i32` | `storage` | size of the value or -1 |
| `storage_set(key_ptr, key_len, ptr, len) -> i32` | `storage` | stores a value, an empty one deletes it; -1 if the storage is full |
| `fetch(uri_ptr, uri_len) -> i32` | `network` | reads an `alter://` page; returns its size or -1 |

## Limits

One run has a budget of 200 million units, roughly one per instruction and one per copied byte. It may use 16 MiB of memory and read 16 pages of at most 4 MiB each; the module may have 8 MiB. An app that breaks a rule is stopped, and its changes to the storage are discarded.

## Example in Rust

```rust
#[link(wasm_import_module = "alternet")]
unsafe extern "C" {
    fn input_len() -> usize;
    fn input_read(ptr: *mut u8, cap: usize) -> usize;
    fn output_write(ptr: *const u8, len: usize);
}

#[unsafe(no_mangle)]
pub extern "C" fn run() -> i32 {
    let mut input = vec![0; unsafe { input_len() }];
    unsafe { input_read(input.as_mut_ptr(), input.len()) };
    let words = String::from_utf8_lossy(&input).split_whitespace().count();
    let text = format!("{words} words");
    unsafe { output_write(text.as_ptr(), text.len()) };
    0
}
```

```sh
rustup target add wasm32-unknown-unknown
rustc --edition 2024 --crate-type cdylib --target wasm32-unknown-unknown -O -C strip=symbols -o app.wasm app.rs
```
