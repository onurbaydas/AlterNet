//! `app.wasm` of an app published by somebody else: loading and running it.
#![no_main]

use alternet_core::apps::{AppManifest, AppStorage, Capability, Limits, PageReader, RunInput, run};
use libfuzzer_sys::fuzz_target;

struct Pages;

impl PageReader for Pages {
    fn own(&mut self, _: &str) -> Option<Vec<u8>> {
        Some(vec![1; 64])
    }

    fn other(&mut self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

fuzz_target!(|wasm: &[u8]| {
    let all = vec![Capability::Clock, Capability::Storage, Capability::Network];
    let manifest = AppManifest {
        name: "fuzz".into(),
        version: String::new(),
        description: String::new(),
        entrypoint: "run".into(),
        capabilities: all.clone(),
    };
    let limits = Limits {
        fuel: 100_000,
        memory_pages: 16,
        ..Limits::default()
    };
    let input = RunInput {
        granted: all,
        input: b"input".to_vec(),
        storage: AppStorage::new(),
        pages: Box::new(Pages),
        limits,
    };
    if let Ok(result) = run(&manifest, wasm, input) {
        assert!(result.output.len() <= limits.output_bytes);
        assert!(result.log.len() <= limits.log_lines);
        assert!(result.fuel_used <= limits.fuel);
    }
});
