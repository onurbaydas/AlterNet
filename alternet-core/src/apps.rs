//! Apps: WebAssembly programs published as part of a site.
//!
//! A site is an app if it contains `app.json` and `app.wasm`. The program runs
//! in an interpreter with a fuel budget and a memory limit. It has no access
//! to files, sockets or the environment; everything it can do is one of the
//! host functions below, and those that touch the outside need a capability
//! that the app requested *and* the user granted. The interface is documented
//! in `docs/APPS.md`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MANIFEST_FILE: &str = "app.json";
pub const WASM_FILE: &str = "app.wasm";
const HOST_MODULE: &str = "alternet";
const MEMORY_EXPORT: &str = "memory";
const WASM_PAGE_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Capability {
    /// Read the current time.
    Clock,
    /// Keep data on this device between runs.
    Storage,
    /// Read pages of other `alter://` sites.
    Network,
}

impl std::str::FromStr for Capability {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, AppError> {
        match s {
            "clock" => Ok(Self::Clock),
            "storage" => Ok(Self::Storage),
            "network" => Ok(Self::Network),
            other => Err(AppError::InvalidManifest(format!(
                "unknown capability `{other}`"
            ))),
        }
    }
}

impl std::fmt::Display for Capability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Clock => "clock",
            Self::Storage => "storage",
            Self::Network => "network",
        })
    }
}

/// Contents of `app.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppManifest {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// Exported function that is called: `() -> i32`.
    #[serde(default = "default_entrypoint")]
    pub entrypoint: String,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

fn default_entrypoint() -> String {
    "run".into()
}

impl AppManifest {
    pub fn parse(json: &[u8]) -> Result<Self, AppError> {
        let manifest: Self =
            serde_json::from_slice(json).map_err(|e| AppError::InvalidManifest(e.to_string()))?;
        if manifest.name.trim().is_empty() || manifest.name.len() > 100 {
            return Err(AppError::InvalidManifest(
                "the name is missing or too long".into(),
            ));
        }
        if manifest.version.len() > 40 || manifest.description.len() > 2000 {
            return Err(AppError::InvalidManifest("a field is too long".into()));
        }
        Ok(manifest)
    }
}

/// Why an app was refused or stopped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    #[error("invalid app.json: {0}")]
    InvalidManifest(String),
    #[error("invalid WebAssembly module: {0}")]
    InvalidModule(String),
    #[error("the app needs `{0}`, which AlterNet does not offer")]
    UnknownImport(String),
    #[error("the app uses `{function}` without permission for `{capability}`")]
    NotPermitted {
        function: String,
        capability: Capability,
    },
    #[error("the app has no function `{0}` of type () -> i32")]
    MissingEntrypoint(String),
    #[error("the app used up its computing budget")]
    OutOfFuel,
    #[error("the app used too much memory")]
    MemoryLimit,
    #[error("the app broke a rule of the sandbox: {0}")]
    Violation(String),
    #[error("the app crashed: {0}")]
    Trap(String),
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Instruction budget. Copying data costs one unit per byte.
    pub fuel: u64,
    pub memory_pages: usize,
    pub wasm_bytes: usize,
    pub output_bytes: usize,
    pub log_lines: usize,
    pub log_line_bytes: usize,
    /// Sum of all keys and values an app may store.
    pub storage_bytes: usize,
    /// Page reads (own site and others) per run.
    pub reads: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            fuel: 200_000_000,
            memory_pages: 256,
            wasm_bytes: 8 * 1024 * 1024,
            output_bytes: 1024 * 1024,
            log_lines: 100,
            log_line_bytes: 1024,
            storage_bytes: 1024 * 1024,
            reads: 16,
        }
    }
}

/// Largest file an app can read at once.
pub const MAX_READ: u64 = 4 * 1024 * 1024;

/// Reads pages for an app. Called from a blocking thread.
pub trait PageReader: Send {
    /// A file of the app's own site.
    fn own(&mut self, path: &str) -> Option<Vec<u8>>;
    /// A page of any site, given as `alter://` address.
    fn other(&mut self, uri: &str) -> Option<Vec<u8>>;
}

pub type AppStorage = BTreeMap<String, serde_bytes::ByteBuf>;

pub struct RunInput {
    pub granted: Vec<Capability>,
    pub input: Vec<u8>,
    pub storage: AppStorage,
    pub pages: Box<dyn PageReader>,
    pub limits: Limits,
}

#[derive(Debug, Clone, Default)]
pub struct RunOutput {
    /// Value returned by the entry point; 0 means success.
    pub status: i32,
    pub output: Vec<u8>,
    pub log: Vec<String>,
    pub fuel_used: u64,
    /// Storage after the run; `None` if unchanged.
    pub storage: Option<AppStorage>,
}

struct Host {
    limits: Limits,
    store_limits: wasmi::StoreLimits,
    input: Vec<u8>,
    output: Vec<u8>,
    log: Vec<String>,
    /// Result of the last read, fetched by the app with `result_read`.
    result: Vec<u8>,
    storage: AppStorage,
    storage_changed: bool,
    pages: Box<dyn PageReader>,
    reads: usize,
}

type Caller<'a> = wasmi::Caller<'a, Host>;

#[derive(Debug)]
struct Violation(String);

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl wasmi::errors::HostError for Violation {}

fn violation(text: impl Into<String>) -> wasmi::Error {
    wasmi::Error::host(Violation(text.into()))
}

fn guest_memory(caller: &Caller<'_>) -> Result<wasmi::Memory, wasmi::Error> {
    match caller.get_export(MEMORY_EXPORT) {
        Some(wasmi::Extern::Memory(memory)) => Ok(memory),
        _ => Err(violation("no exported memory named `memory`")),
    }
}

fn guest_range(ptr: i32, len: i32, size: usize) -> Result<std::ops::Range<usize>, wasmi::Error> {
    let start = ptr as u32 as usize;
    let end = start
        .checked_add(len as u32 as usize)
        .filter(|end| *end <= size)
        .ok_or_else(|| violation("pointer outside of the memory"))?;
    Ok(start..end)
}

/// Copying is paid for, so host functions cannot multiply the work of an app.
fn charge(caller: &mut Caller<'_>, bytes: usize) -> Result<(), wasmi::Error> {
    match caller.get_fuel()?.checked_sub(bytes as u64) {
        Some(left) => caller.set_fuel(left),
        None => {
            caller.set_fuel(0)?;
            Err(wasmi::TrapCode::OutOfFuel.into())
        }
    }
}

fn read_guest(
    caller: &mut Caller<'_>,
    ptr: i32,
    len: i32,
    max: usize,
) -> Result<Vec<u8>, wasmi::Error> {
    if len as u32 as usize > max {
        return Err(violation(format!("more than {max} bytes at once")));
    }
    let memory = guest_memory(caller)?;
    let data = memory.data(&*caller);
    let bytes = data[guest_range(ptr, len, data.len())?].to_vec();
    charge(caller, bytes.len())?;
    Ok(bytes)
}

fn read_text(
    caller: &mut Caller<'_>,
    ptr: i32,
    len: i32,
    max: usize,
) -> Result<String, wasmi::Error> {
    String::from_utf8(read_guest(caller, ptr, len, max)?)
        .map_err(|_| violation("text is not UTF-8"))
}

fn write_guest(
    caller: &mut Caller<'_>,
    ptr: i32,
    cap: i32,
    src: &[u8],
) -> Result<i32, wasmi::Error> {
    let memory = guest_memory(caller)?;
    let range = guest_range(ptr, cap, memory.data_size(&*caller))?;
    let n = src.len().min(range.len());
    charge(caller, n)?;
    memory.data_mut(&mut *caller)[range.start..range.start + n].copy_from_slice(&src[..n]);
    Ok(n as i32)
}

fn size(len: usize) -> i32 {
    i32::try_from(len).unwrap_or(i32::MAX)
}

fn read_page(
    mut caller: Caller<'_>,
    ptr: i32,
    len: i32,
    read: fn(&mut dyn PageReader, &str) -> Option<Vec<u8>>,
) -> Result<i32, wasmi::Error> {
    let target = read_text(&mut caller, ptr, len, 4096)?;
    let host = caller.data_mut();
    host.reads += 1;
    if host.reads > host.limits.reads {
        return Err(violation("too many pages read"));
    }
    host.result = Vec::new();
    match read(&mut *host.pages, &target) {
        Some(data) => {
            host.result = data;
            Ok(size(host.result.len()))
        }
        None => Ok(-1),
    }
}

/// Capability a host function needs, or `Err` if it does not exist.
fn required(function: &str) -> Result<Option<Capability>, ()> {
    match function {
        "log" | "input_len" | "input_read" | "output_write" | "result_read" | "site_read" => {
            Ok(None)
        }
        "now_ms" => Ok(Some(Capability::Clock)),
        "storage_get" | "storage_set" => Ok(Some(Capability::Storage)),
        "fetch" => Ok(Some(Capability::Network)),
        _ => Err(()),
    }
}

fn link(linker: &mut wasmi::Linker<Host>, function: &str) -> Result<(), wasmi::Error> {
    match function {
        "log" => linker.func_wrap(
            HOST_MODULE,
            "log",
            |mut caller: Caller<'_>, ptr: i32, len: i32| -> Result<(), wasmi::Error> {
                let max = caller.data().limits.log_line_bytes;
                let line = read_guest(&mut caller, ptr, len, max)?;
                let host = caller.data_mut();
                if host.log.len() < host.limits.log_lines {
                    host.log.push(String::from_utf8_lossy(&line).into_owned());
                }
                Ok(())
            },
        ),
        "input_len" => linker.func_wrap(HOST_MODULE, "input_len", |caller: Caller<'_>| {
            size(caller.data().input.len())
        }),
        "input_read" => linker.func_wrap(
            HOST_MODULE,
            "input_read",
            |mut caller: Caller<'_>, ptr: i32, cap: i32| -> Result<i32, wasmi::Error> {
                let input = std::mem::take(&mut caller.data_mut().input);
                let written = write_guest(&mut caller, ptr, cap, &input);
                caller.data_mut().input = input;
                written
            },
        ),
        "output_write" => linker.func_wrap(
            HOST_MODULE,
            "output_write",
            |mut caller: Caller<'_>, ptr: i32, len: i32| -> Result<(), wasmi::Error> {
                let host = caller.data();
                let left = host.limits.output_bytes - host.output.len();
                let data = read_guest(&mut caller, ptr, len, left)?;
                caller.data_mut().output.extend_from_slice(&data);
                Ok(())
            },
        ),
        "result_read" => linker.func_wrap(
            HOST_MODULE,
            "result_read",
            |mut caller: Caller<'_>, ptr: i32, cap: i32| -> Result<i32, wasmi::Error> {
                let result = std::mem::take(&mut caller.data_mut().result);
                let written = write_guest(&mut caller, ptr, cap, &result);
                caller.data_mut().result = result;
                written
            },
        ),
        "site_read" => linker.func_wrap(
            HOST_MODULE,
            "site_read",
            |caller: Caller<'_>, ptr: i32, len: i32| {
                read_page(caller, ptr, len, |pages, path| pages.own(path))
            },
        ),
        "fetch" => linker.func_wrap(
            HOST_MODULE,
            "fetch",
            |caller: Caller<'_>, ptr: i32, len: i32| {
                read_page(caller, ptr, len, |pages, uri| pages.other(uri))
            },
        ),
        "now_ms" => linker.func_wrap(HOST_MODULE, "now_ms", |_: Caller<'_>| -> i64 {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64)
        }),
        "storage_get" => linker.func_wrap(
            HOST_MODULE,
            "storage_get",
            |mut caller: Caller<'_>, key: i32, key_len: i32| -> Result<i32, wasmi::Error> {
                let key = read_text(&mut caller, key, key_len, 256)?;
                let host = caller.data_mut();
                let value = host.storage.get(&key).map(|v| v.to_vec());
                let len = value.as_ref().map_or(-1, |v| size(v.len()));
                charge(&mut caller, value.as_ref().map_or(0, Vec::len))?;
                caller.data_mut().result = value.unwrap_or_default();
                Ok(len)
            },
        ),
        "storage_set" => linker.func_wrap(
            HOST_MODULE,
            "storage_set",
            |mut caller: Caller<'_>,
             key: i32,
             key_len: i32,
             value: i32,
             value_len: i32|
             -> Result<i32, wasmi::Error> {
                let max = caller.data().limits.storage_bytes;
                let key = read_text(&mut caller, key, key_len, 256)?;
                let value = read_guest(&mut caller, value, value_len, max)?;
                let entries = caller.data().storage.len();
                charge(&mut caller, entries * 16)?;
                let host = caller.data_mut();
                let others: usize = host
                    .storage
                    .iter()
                    .filter(|(k, _)| **k != key)
                    .map(|(k, v)| k.len() + v.len())
                    .sum();
                if others + key.len() + value.len() > max {
                    return Ok(-1);
                }
                if value.is_empty() {
                    host.storage.remove(&key);
                } else {
                    host.storage.insert(key, value.into());
                }
                host.storage_changed = true;
                Ok(0)
            },
        ),
        _ => return Err(violation("unknown function")),
    }
    .map(|_| ())
    .map_err(|e| wasmi::Error::new(e.to_string()))
}

fn run_error(error: wasmi::Error) -> AppError {
    use wasmi::errors::ErrorKind;
    if let Some(violation) = error.downcast_ref::<Violation>() {
        return AppError::Violation(violation.0.clone());
    }
    match error.as_trap_code() {
        Some(wasmi::TrapCode::OutOfFuel) => return AppError::OutOfFuel,
        Some(wasmi::TrapCode::GrowthOperationLimited) => return AppError::MemoryLimit,
        _ => {}
    }
    match error.kind() {
        ErrorKind::Fuel(_) => AppError::OutOfFuel,
        ErrorKind::Memory(_) => AppError::MemoryLimit,
        _ => AppError::Trap(error.to_string()),
    }
}

/// Runs an app to completion. Blocking and CPU-bound.
pub fn run(manifest: &AppManifest, wasm: &[u8], input: RunInput) -> Result<RunOutput, AppError> {
    let limits = input.limits;
    if wasm.len() > limits.wasm_bytes {
        return Err(AppError::InvalidModule("the file is too large".into()));
    }
    let mut config = wasmi::Config::default();
    config
        .consume_fuel(true)
        .allow_start_fn(false)
        .wasm_multi_memory(false)
        .enforced_limits(wasmi::EnforcedLimits::strict());
    let engine = wasmi::Engine::new(&config);
    let module =
        wasmi::Module::new(&engine, wasm).map_err(|e| AppError::InvalidModule(e.to_string()))?;

    let mut linker = wasmi::Linker::new(&engine);
    let mut linked = Vec::new();
    for import in module.imports() {
        let name = import.name();
        let unknown = || AppError::UnknownImport(format!("{}.{name}", import.module()));
        if import.module() != HOST_MODULE || !matches!(import.ty(), wasmi::ExternType::Func(_)) {
            return Err(unknown());
        }
        if let Some(capability) = required(name).map_err(|()| unknown())?
            && !(manifest.capabilities.contains(&capability) && input.granted.contains(&capability))
        {
            return Err(AppError::NotPermitted {
                function: name.to_string(),
                capability,
            });
        }
        if !linked.contains(&name) {
            link(&mut linker, name).map_err(|e| AppError::Trap(e.to_string()))?;
            linked.push(name);
        }
    }

    let host = Host {
        limits,
        store_limits: wasmi::StoreLimitsBuilder::new()
            .memory_size(limits.memory_pages * WASM_PAGE_SIZE)
            .memories(1)
            .tables(1)
            .table_elements(10_000)
            .instances(1)
            .trap_on_grow_failure(true)
            .build(),
        input: input.input,
        output: Vec::new(),
        log: Vec::new(),
        result: Vec::new(),
        storage: input.storage,
        storage_changed: false,
        pages: input.pages,
        reads: 0,
    };
    let mut store = wasmi::Store::new(&engine, host);
    store.limiter(|host| &mut host.store_limits);
    store.set_fuel(limits.fuel).map_err(run_error)?;
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(run_error)?;
    let entry = instance
        .get_typed_func::<(), i32>(&store, &manifest.entrypoint)
        .map_err(|_| AppError::MissingEntrypoint(manifest.entrypoint.clone()))?;
    let status = entry.call(&mut store, ()).map_err(run_error)?;
    let fuel_used = limits.fuel - store.get_fuel().unwrap_or(0);
    let host = store.into_data();
    Ok(RunOutput {
        status,
        output: host.output,
        log: host.log,
        fuel_used,
        storage: host.storage_changed.then_some(host.storage),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pages;

    impl PageReader for Pages {
        fn own(&mut self, path: &str) -> Option<Vec<u8>> {
            (path == "/data.txt").then(|| b"own data".to_vec())
        }

        fn other(&mut self, _: &str) -> Option<Vec<u8>> {
            Some(b"other site".to_vec())
        }
    }

    fn exec(
        capabilities: &[Capability],
        granted: &[Capability],
        wat: &str,
    ) -> Result<RunOutput, AppError> {
        let manifest = AppManifest {
            name: "test".into(),
            version: String::new(),
            description: String::new(),
            entrypoint: "run".into(),
            capabilities: capabilities.to_vec(),
        };
        run(
            &manifest,
            &wat::parse_str(wat).unwrap(),
            RunInput {
                granted: granted.to_vec(),
                input: b"hello".to_vec(),
                storage: AppStorage::new(),
                pages: Box::new(Pages),
                limits: Limits {
                    fuel: 1_000_000,
                    memory_pages: 4,
                    ..Limits::default()
                },
            },
        )
    }

    const ECHO: &str = r#"(module
        (import "alternet" "input_read" (func $in (param i32 i32) (result i32)))
        (import "alternet" "output_write" (func $out (param i32 i32)))
        (memory (export "memory") 1)
        (func (export "run") (result i32)
            (call $out (i32.const 0) (call $in (i32.const 0) (i32.const 100)))
            (i32.const 7)))"#;

    #[test]
    fn echo() {
        let out = exec(&[], &[], ECHO).unwrap();
        assert_eq!(
            (out.status, out.output.as_slice()),
            (7, b"hello".as_slice())
        );
        assert!(out.fuel_used > 0 && out.storage.is_none());
    }

    #[test]
    fn capability_must_be_requested_and_granted() {
        let wat = r#"(module (import "alternet" "now_ms" (func $now (result i64)))
            (func (export "run") (result i32) (i32.wrap_i64 (call $now))))"#;
        let clock = [Capability::Clock];
        assert!(exec(&clock, &clock, wat).is_ok());
        for (requested, granted) in [(&clock[..], &[][..]), (&[], &clock)] {
            assert!(matches!(
                exec(requested, granted, wat),
                Err(AppError::NotPermitted { .. })
            ));
        }
    }

    #[test]
    fn foreign_imports_are_refused() {
        let wat = r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
            (func (export "run") (result i32) (i32.const 0)))"#;
        assert!(matches!(
            exec(&[], &[], wat),
            Err(AppError::UnknownImport(_))
        ));
    }

    #[test]
    fn runaway_apps_are_stopped() {
        let endless = r#"(module (func (export "run") (result i32) (loop (br 0)) (i32.const 0)))"#;
        assert_eq!(exec(&[], &[], endless).unwrap_err(), AppError::OutOfFuel);
        let hungry = r#"(module (memory (export "memory") 1)
            (func (export "run") (result i32) (memory.grow (i32.const 100))))"#;
        assert_eq!(exec(&[], &[], hungry).unwrap_err(), AppError::MemoryLimit);
        let pointer = r#"(module (import "alternet" "output_write" (func $out (param i32 i32)))
            (memory (export "memory") 1)
            (func (export "run") (result i32) (call $out (i32.const -8) (i32.const 100)) (i32.const 0)))"#;
        assert!(matches!(
            exec(&[], &[], pointer),
            Err(AppError::Violation(_))
        ));
    }

    #[test]
    fn storage_and_own_files() {
        let wat = r#"(module
            (import "alternet" "storage_set" (func $set (param i32 i32 i32 i32) (result i32)))
            (import "alternet" "storage_get" (func $get (param i32 i32) (result i32)))
            (import "alternet" "site_read" (func $site (param i32 i32) (result i32)))
            (import "alternet" "result_read" (func $read (param i32 i32) (result i32)))
            (import "alternet" "output_write" (func $out (param i32 i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "key")
            (data (i32.const 10) "/data.txt")
            (func (export "run") (result i32)
                (drop (call $set (i32.const 0) (i32.const 3) (i32.const 0) (i32.const 2)))
                (drop (call $site (i32.const 10) (i32.const 9)))
                (call $out (i32.const 100) (call $read (i32.const 100) (i32.const 50)))
                (call $get (i32.const 0) (i32.const 3))))"#;
        let caps = [Capability::Storage];
        let out = exec(&caps, &caps, wat).unwrap();
        assert_eq!(out.status, 2);
        assert_eq!(out.output, b"own data");
        assert_eq!(out.storage.unwrap()["key"].as_slice(), b"ke");
    }

    #[test]
    fn manifests() {
        let m = AppManifest::parse(br#"{"name":"Clock","capabilities":["clock"]}"#).unwrap();
        assert_eq!(m.entrypoint, "run");
        for bad in [
            r#"{"name":""}"#,
            r#"{"name":"x","capabilities":["files"]}"#,
            "nope",
        ] {
            assert!(AppManifest::parse(bad.as_bytes()).is_err(), "{bad}");
        }
    }
}
