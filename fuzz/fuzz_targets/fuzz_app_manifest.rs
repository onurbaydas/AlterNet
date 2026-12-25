//! `app.json` of an app published by somebody else.
#![no_main]

use alternet_core::apps::AppManifest;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(manifest) = AppManifest::parse(data) {
        assert!(!manifest.name.trim().is_empty());
        for capability in &manifest.capabilities {
            assert_eq!(capability.to_string().parse(), Ok(*capability));
        }
    }
});
